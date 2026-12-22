// Reads the web app with the TypeScript compiler and writes what it says to and
// reads from servers: `openapi.json`, `routes.json`, `gaps.json`, `GAPS.md`.
//
//   packages/web/node_modules/.bin/tsx apps/tizen-native/api/extract.ts
import { createRequire } from 'node:module';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type * as Ts from '../../../packages/web/node_modules/typescript';
import { EXTERNAL, FETCHES, NOT_SERVER } from './external';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
const web = join(root, 'packages/web');
const ts: typeof Ts = createRequire(join(web, 'package.json'))('typescript');

const config = ts.readConfigFile(join(web, 'tsconfig.json'), ts.sys.readFile);
const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, web);
// The engine's source, so its types are there whether or not it is built.
const program = ts.createProgram(parsed.fileNames, {
  ...parsed.options,
  baseUrl: web,
  ignoreDeprecations: '6.0',
  paths: { ...parsed.options.paths, '@aiostreams/core': ['../core/src/index.ts'] },
});
const checker = program.getTypeChecker();
const parity = readFileSync(join(here, '../crates/werk-core/tests/parity.rs'), 'utf8');
const hidden = [...parity.split('const NOT_ON_TV')[1].split('];')[0].matchAll(/^\s*"src\/([^"]+)"/gm)].map(
  (m) => m[1]
);
const sources = program
  .getSourceFiles()
  .filter(
    (f) =>
      f.fileName.startsWith(join(web, 'src/')) &&
      !/\.test\.tsx?$/.test(f.fileName) &&
      !hidden.some((h) => relative(join(web, 'src'), f.fileName).startsWith(h))
  );
const short = (f: Ts.SourceFile) => relative(join(web, 'src'), f.fileName);

const problems: string[] = [];
const at = (node: Ts.Node) => {
  const file = node.getSourceFile();
  return `${short(file)}:${file.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
};

function walk(node: Ts.Node, visit: (n: Ts.Node) => void) {
  visit(node);
  node.forEachChild((c) => walk(c, visit));
}

// A type that didn't resolve would read as `any` and lose its fields.
for (const file of sources)
  for (const d of program.getSemanticDiagnostics(file))
    if (d.code === 2307 || d.code === 2305)
      problems.push(`${short(file)}: ${ts.flattenDiagnosticMessageText(d.messageText, ' ')}`);

// ---------------------------------------------------------------- field reads

/** Every property declaration the web app reads somewhere. */
const read = new Map<Ts.Declaration, Set<string>>();

function note(type: Ts.Type | undefined, name: string, from: string) {
  if (!type) return;
  const property = checker.getPropertyOfType(checker.getNonNullableType(type), name);
  for (const d of property?.declarations ?? []) {
    const files = read.get(d) ?? new Set<string>();
    read.set(d, files.add(from));
  }
}

for (const file of sources)
  walk(file, (node) => {
    if (ts.isPropertyAccessExpression(node)) {
      note(checker.getTypeAtLocation(node.expression), node.name.text, short(file));
    } else if (
      ts.isElementAccessExpression(node) &&
      ts.isStringLiteralLike(node.argumentExpression)
    ) {
      note(checker.getTypeAtLocation(node.expression), node.argumentExpression.text, short(file));
    } else if (ts.isBindingElement(node) && ts.isObjectBindingPattern(node.parent)) {
      const key = node.propertyName ?? node.name;
      if (ts.isIdentifier(key) || ts.isStringLiteral(key))
        note(checker.getTypeAtLocation(node.parent), key.text, short(file));
    }
  });

// ---------------------------------------------------------------- extensions

/** Fields the server adds to a type, declared where the web reads them: `x as { … }`. */
const extensions = new Map<Ts.Symbol, Map<string, Ts.Type[]>>();

/** The type itself, past `null` and lists. */
function element(type: Ts.Type): Ts.Type {
  const real = checker.getNonNullableType(type);
  return checker.isArrayType(real)
    ? element(checker.getTypeArguments(real as Ts.TypeReference)[0]!)
    : real;
}

for (const file of sources)
  walk(file, (node) => {
    if (!ts.isAsExpression(node)) return;
    const from = element(checker.getTypeAtLocation(node.expression));
    const symbol = from.aliasSymbol ?? from.getSymbol();
    if (!symbol || symbol.getName().startsWith('__')) return;
    // Only casts of what a server sends: the SDK's types and the web's own.
    if (!symbol.declarations?.some((d) => /jellyfin|\/src\/lib\//.test(d.getSourceFile().fileName))) return;
    for (const property of checker.getPropertiesOfType(element(checker.getTypeAtLocation(node)))) {
      if (checker.getPropertyOfType(from, property.getName())) continue;
      const added = extensions.get(symbol) ?? new Map<string, Ts.Type[]>();
      extensions.set(symbol, added);
      const types = added.get(property.getName()) ?? [];
      added.set(property.getName(), [...types, checker.getTypeOfSymbol(property)]);
    }
  });

// ------------------------------------------------------------------- schemas

export type Schema = {
  $ref?: string;
  type?: string;
  enum?: (string | number)[];
  items?: Schema;
  properties?: Record<string, Schema>;
  required?: string[];
  additionalProperties?: Schema;
  anyOf?: Schema[];
  nullable?: boolean;
};

const components: Record<string, Schema> = {};
/** Which web files read each field of each named type. */
const readers = new Map<string, Map<string, string[]>>();
const named = new Map<Ts.Type, string>();

function nameOf(type: Ts.Type): string | null {
  const symbol = type.aliasSymbol ?? type.getSymbol();
  const name = symbol?.getName();
  if (!name || name.startsWith('__')) return null;
  if (['Array', 'Record', 'Partial', 'Pick', 'Omit', 'Required'].includes(name)) return null;
  return name;
}

function schema(type: Ts.Type, prune: boolean, seen = 0): Schema {
  if (seen > 8) return {};
  const flags = type.flags;
  if (flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)) return {};
  if (flags & ts.TypeFlags.StringLiteral)
    return { type: 'string', enum: [(type as Ts.StringLiteralType).value] };
  if (flags & ts.TypeFlags.NumberLiteral)
    return { type: 'number', enum: [(type as Ts.NumberLiteralType).value] };
  if (flags & ts.TypeFlags.StringLike) return { type: 'string' };
  if (flags & ts.TypeFlags.NumberLike) return { type: 'number' };
  if (flags & ts.TypeFlags.BooleanLike) return { type: 'boolean' };
  if (flags & ts.TypeFlags.Null) return { type: 'null' };
  if (type.isUnion()) {
    const real = type.types.filter(
      (t) => !(t.flags & (ts.TypeFlags.Undefined | ts.TypeFlags.Null | ts.TypeFlags.Void))
    );
    const nullable = type.types.some((t) => t.flags & ts.TypeFlags.Null) || undefined;
    const parts = real.map((t) => schema(t, prune, seen + 1));
    if (parts.length === 0) return { type: 'null' };
    if (parts.every((p) => p.type === 'boolean')) return { type: 'boolean', nullable };
    if (parts.every((p) => p.enum && p.type === parts[0].type))
      return { type: parts[0].type, enum: parts.flatMap((p) => p.enum!), nullable };
    if (parts.length === 1) return { ...parts[0], nullable };
    return { anyOf: parts, nullable };
  }
  if (checker.isArrayType(type) || checker.isTupleType(type)) {
    const [item] = checker.getTypeArguments(type as Ts.TypeReference);
    return { type: 'array', items: item ? schema(item, prune, seen) : {} };
  }
  if (type.getCallSignatures().length) return {};
  const properties = checker.getPropertiesOfType(type);
  const index = checker.getIndexTypeOfType(type, ts.IndexKind.String);
  if (!properties.length)
    return index
      ? { type: 'object', additionalProperties: schema(index, prune, seen + 1) }
      : { type: 'object' };

  const name = nameOf(type);
  if (name) {
    const known = named.get(type);
    if (known) return { $ref: `#/components/schemas/${known}` };
    let unique = name;
    for (let i = 2; unique in components; i++) unique = `${name}${i}`;
    named.set(type, unique);
    components[unique] = {};
    components[unique] = object(type, properties, prune, 0);
    readers.set(
      unique,
      new Map(
        properties.map((p) => [
          p.getName(),
          [...new Set((p.declarations ?? []).flatMap((d) => [...(read.get(d) ?? [])]))],
        ])
      )
    );
    return { $ref: `#/components/schemas/${unique}` };
  }
  return object(type, properties, prune, seen + 1);
}

function object(type: Ts.Type, properties: Ts.Symbol[], prune: boolean, seen: number): Schema {
  const used = properties.filter((p) => p.declarations?.some((d) => read.has(d)));
  // A value the web only passes on is kept whole.
  const kept = prune && used.length ? used : properties;
  const out: Schema = { type: 'object', properties: {} };
  const required: string[] = [];
  for (const p of kept) {
    const declared = checker.getTypeOfSymbol(p);
    out.properties![p.getName()] = schema(declared, prune, seen);
    if (!(p.flags & ts.SymbolFlags.Optional)) required.push(p.getName());
  }
  const symbol = type.aliasSymbol ?? type.getSymbol();
  for (const [name, types] of (symbol && extensions.get(symbol)) || []) {
    const all = types.map((t) => {
      const s = schema(checker.getNonNullableType(t), false, seen);
      return s.$ref && types.length > 1 ? components[s.$ref.split('/').at(-1)!]! : s;
    });
    // Each cast names the part it reads; together they are the whole.
    out.properties![name] =
      all.length > 1 && all.every((a) => a.properties)
        ? { type: 'object', properties: Object.assign({}, ...all.map((a) => a.properties)) }
        : all[0]!;
  }
  if (required.length) out.required = required;
  return out;
}

// --------------------------------------------------------------------- calls

const METHODS = ['request', 'get', 'post', 'delete'];
const clientFile = sources.find((f) => short(f) === 'lib/jellyfin/client.ts')!;
const methods = new Map<Ts.Declaration, string>();
walk(clientFile, (n) => {
  if (ts.isMethodDeclaration(n) && ts.isClassDeclaration(n.parent)) {
    const name = n.name.getText();
    if (METHODS.includes(name) || name === 'url') methods.set(n, name);
  }
});

/** `${session.Id}` reads as `{sessionId}`. */
function param(expression: Ts.Expression): string {
  const text = expression.getText().replace(/[?!]/g, '');
  const parts = text.split('.').filter((p) => /^[A-Za-z_]\w*$/.test(p));
  if (!parts.length) return 'value';
  const last = parts.at(-1)!;
  if (/^id$/i.test(last) && parts.length > 1) return `${parts.at(-2)}Id`;
  return last;
}

/** The path templates an expression can be. */
function paths(expression: Ts.Expression, depth = 0): string[] {
  if (depth > 5) return [];
  if (ts.isStringLiteralLike(expression)) return [expression.text];
  if (ts.isTemplateExpression(expression)) {
    let out = [expression.head.text];
    for (const span of expression.templateSpans) {
      const type = checker.getTypeAtLocation(span.expression);
      const choices = type.isUnion() ? type.types : [type];
      const literals = choices.every((t) => t.isStringLiteral())
        ? choices.map((t) => (t as Ts.StringLiteralType).value)
        : null;
      let built: string[] = [];
      if (ts.isCallExpression(span.expression)) {
        const d = checker.getSymbolAtLocation(span.expression.expression)?.valueDeclaration;
        if (d && ts.isVariableDeclaration(d) && d.initializer && ts.isArrowFunction(d.initializer))
          built = paths(d.initializer.body as Ts.Expression, depth + 1);
      }
      const fills = literals ?? (built.length ? built : [`{${param(span.expression)}}`]);
      out = out.flatMap((head) => fills.map((f) => head + f + span.literal.text));
    }
    return out;
  }
  if (ts.isConditionalExpression(expression))
    return [...paths(expression.whenTrue, depth + 1), ...paths(expression.whenFalse, depth + 1)];
  if (ts.isParenthesizedExpression(expression)) return paths(expression.expression, depth + 1);
  if (ts.isIdentifier(expression)) {
    const d = checker.getSymbolAtLocation(expression)?.valueDeclaration;
    if (d && ts.isVariableDeclaration(d) && d.initializer) return paths(d.initializer, depth + 1);
  }
  const type = checker.getTypeAtLocation(expression);
  const choices = type.isUnion() ? type.types : [type];
  if (choices.every((t) => t.isStringLiteral()))
    return choices.map((t) => (t as Ts.StringLiteralType).value);
  return [];
}

/** The keys an options object can carry, with their types. */
function keys(
  expression: Ts.Expression | undefined,
  into: Map<string, Ts.Type>,
  depth = 0
): boolean {
  if (!expression || depth > 6) return true;
  if (expression.kind === ts.SyntaxKind.UndefinedKeyword) return true;
  if (ts.isIdentifier(expression)) {
    if (expression.text === 'undefined') return true;
    const d = checker.getSymbolAtLocation(expression)?.valueDeclaration;
    if (d && ts.isVariableDeclaration(d) && d.initializer)
      return keys(d.initializer, into, depth + 1);
  }
  if (ts.isObjectLiteralExpression(expression)) {
    let whole = true;
    for (const p of expression.properties) {
      if (ts.isSpreadAssignment(p)) whole = keys(p.expression, into, depth + 1) && whole;
      else if (p.name && !ts.isComputedPropertyName(p.name)) {
        const value = ts.isPropertyAssignment(p) ? p.initializer : p.name;
        into.set(p.name.getText().replace(/['"]/g, ''), checker.getTypeAtLocation(value));
      }
    }
    return whole;
  }
  if (ts.isConditionalExpression(expression)) {
    const a = keys(expression.whenTrue, into, depth + 1);
    return keys(expression.whenFalse, into, depth + 1) && a;
  }
  if (ts.isParenthesizedExpression(expression))
    return keys(expression.expression, into, depth + 1);
  if (ts.isBinaryExpression(expression)) return keys(expression.right, into, depth + 1);
  if (ts.isIdentifier(expression)) {
    const d = checker.getSymbolAtLocation(expression)?.valueDeclaration;
    const holder = d && ts.isParameter(d) ? d.parent : undefined;
    if (holder && ts.isArrowFunction(holder) && ts.isVariableDeclaration(holder.parent)) {
      const index = holder.parameters.indexOf(d as Ts.ParameterDeclaration);
      let asked = false;
      walk(holder.getSourceFile(), (n) => {
        if (
          ts.isCallExpression(n) &&
          checker.getResolvedSignature(n)?.declaration === holder
        ) {
          keys(n.arguments[index], into, depth + 1);
          asked = true;
        }
      });
      if (asked) return true;
    }
  }
  const type = checker.getNonNullableType(checker.getTypeAtLocation(expression));
  let any = false;
  for (const part of type.isUnion() ? type.types : [type])
    for (const p of checker.getPropertiesOfType(part)) {
      into.set(p.getName(), checker.getTypeOfSymbol(p));
      any = true;
    }
  return any;
}

interface Call {
  method: string;
  path: string;
  query: Map<string, Ts.Type>;
  body: Ts.Type | null;
  response: Ts.Type | null;
  /** An address handed to a player or an image, not a JSON call. */
  address: boolean;
  from: string;
}

const calls: Call[] = [];
const wrappers = new Set<Ts.Declaration>();

for (const file of sources)
  walk(file, (node) => {
    if (!ts.isCallExpression(node)) return;
    const declaration = checker.getResolvedSignature(node)?.declaration as Ts.Declaration | undefined;
    const method = declaration && methods.get(declaration);
    const path = node.arguments[0];
    if (!method || method === 'request' || !path || !ts.isIdentifier(path)) return;
    const d = checker.getSymbolAtLocation(path)?.valueDeclaration;
    if (d && ts.isParameter(d) && ts.isArrowFunction(d.parent)) {
      methods.set(d.parent, method);
      wrappers.add(d.parent);
    }
  });

for (const file of sources) {
  if (file === clientFile) continue;
  walk(file, (node) => {
    if (!ts.isCallExpression(node)) return;
    const signature = checker.getResolvedSignature(node);
    const method = signature?.declaration && methods.get(signature.declaration as Ts.Declaration);
    if (!method) return;
    let args = [...node.arguments];
    let verb = method;
    let init: Ts.Expression | undefined;
    if (method === 'request') {
      verb = (args[0] as Ts.StringLiteral).text.toLowerCase();
      init = args[2];
      args = args.slice(1);
    }
    const found = paths(args[0]);
    if (!found.length) {
      // A wrapper's own call, or an address the server handed out.
      const d = ts.isIdentifier(args[0]) && checker.getSymbolAtLocation(args[0])?.valueDeclaration;
      if (d && ts.isParameter(d) && methods.has(d.parent as Ts.Declaration)) return;
      if (method === 'url') return;
      return void problems.push(`path not readable at ${at(node)}`);
    }

    let queryExpression: Ts.Expression | undefined;
    let bodyExpression: Ts.Expression | undefined;
    if (method === 'request') {
      if (init && ts.isObjectLiteralExpression(init))
        for (const p of init.properties) {
          const name = p.name?.getText();
          const value = ts.isPropertyAssignment(p)
            ? p.initializer
            : ts.isShorthandPropertyAssignment(p)
              ? p.name
              : undefined;
          if (name === 'query') queryExpression = value;
          if (name === 'body') bodyExpression = value;
        }
    } else if (method === 'post') {
      bodyExpression = args[1];
      queryExpression = args[2];
    } else {
      queryExpression = args[1];
    }

    const query = new Map<string, Ts.Type>();
    if (!keys(queryExpression, query)) problems.push(`query not readable at ${at(node)}`);

    let body: Ts.Type | null = null;
    if (bodyExpression && bodyExpression.getText() !== 'undefined')
      body = checker.getNonNullableType(checker.getTypeAtLocation(bodyExpression));

    let response: Ts.Type | null = null;
    if (method !== 'url' && !wrappers.has(signature!.declaration as Ts.Declaration)) {
      const returned = checker.getReturnTypeOfSignature(signature!);
      const [value] = checker.getTypeArguments(returned as Ts.TypeReference);
      if (value && !(value.flags & (ts.TypeFlags.Unknown | ts.TypeFlags.Void))) response = value;
    }

    for (const raw of found) {
      const [path, inline] = raw.split('?');
      for (const pair of inline?.split('&') ?? []) {
        const key = pair.split('=')[0];
        if (/^\w+$/.test(key)) query.set(key, checker.getStringType());
      }
      calls.push({
        method: method === 'url' ? 'get' : verb,
        path,
        query,
        body,
        response,
        address: method === 'url',
        from: at(node),
      });
    }
  });
}

// -------------------------------------------- everything that isn't the client

/** The declared return or value type of `name` in `file`. */
function typeOf(file: string, name: string): Ts.Type {
  const source = sources.find((f) => short(f) === file);
  if (!source) throw new Error(`no ${file}`);
  let found: Ts.Type | undefined;
  walk(source, (n) => {
    if (found) return;
    if (
      (ts.isInterfaceDeclaration(n) || ts.isTypeAliasDeclaration(n)) &&
      n.name.text === name
    )
      found = checker.getTypeAtLocation(n.name);
    else if (ts.isImportSpecifier(n) && n.name.text === name)
      found = checker.getDeclaredTypeOfSymbol(
        checker.getAliasedSymbol(checker.getSymbolAtLocation(n.name)!)
      );
    else if (ts.isFunctionDeclaration(n) && n.name?.text === name) {
      const returned = checker.getReturnTypeOfSignature(checker.getSignatureFromDeclaration(n)!);
      found = checker.getTypeArguments(returned as Ts.TypeReference)[0] ?? returned;
    }
  });
  if (!found) throw new Error(`no ${name} in ${file}`);
  return found;
}

// Anything that opens a connection must be accounted for.
for (const file of sources) {
  if (file === clientFile) continue;
  const name = short(file);
  let opens = false;
  walk(file, (n) => {
    if (
      (ts.isCallExpression(n) &&
        n.expression.getText() === 'fetch' &&
        checker
          .getSymbolAtLocation(n.expression)
          ?.declarations?.some((d) => d.getSourceFile().fileName.includes('lib.dom'))) ||
      (ts.isNewExpression(n) && /^(WebSocket|EventSource|XMLHttpRequest)$/.test(n.expression.getText()))
    )
      opens = true;
  });
  if (opens && !(name in FETCHES) && !EXTERNAL.some((e) => e.from === name))
    problems.push(`unaccounted connection in ${name}`);
}

// ------------------------------------------------------------------- openapi

const shape = (path: string) => path.replace(/\{[^}]*\}/g, '{}');

function operationId(method: string, path: string) {
  const words = path
    .slice(1)
    .split('/')
    .filter(Boolean)
    .map((p) => (p.startsWith('{') ? `By${p[1].toUpperCase()}${p.slice(2, -1)}` : p));
  return method + words.map((w) => w.replace(/[^A-Za-z0-9]/g, '')).map((w) => w[0].toUpperCase() + w.slice(1)).join('');
}

interface Operation {
  operationId: string;
  method: string;
  path: string;
  server: string;
  address: boolean;
  query: Record<string, Schema>;
  body: Schema | null;
  responses: Schema[];
  web: string[];
}

const operations = new Map<string, Operation>();

function add(
  call: Omit<Call, 'response' | 'body' | 'query' | 'from'> & {
    from: string;
    server: string;
  },
  query: Record<string, Schema>,
  body: Schema | null,
  response: Schema | null
) {
  const key = `${call.server} ${call.method} ${shape(call.path)}`;
  let op = operations.get(key);
  if (!op) {
    op = {
      operationId: operationId(call.method, call.path),
      method: call.method,
      path: call.path,
      server: call.server,
      address: call.address,
      query: {},
      body: null,
      responses: [],
      web: [],
    };
    operations.set(key, op);
  }
  op.address &&= call.address;
  Object.assign(op.query, query);
  // Each caller sends its own fields; the call can carry any of them.
  if (body && op.body && JSON.stringify(body) !== JSON.stringify(op.body)) {
    const object = (r: Schema) => (r.$ref ? components[r.$ref.split('/').at(-1)!]! : r);
    const both = { ...object(op.body).properties, ...object(body).properties };
    if (Object.keys(both).length) op.body = { type: 'object', properties: both };
  } else if (body) op.body = body;
  if (response && !op.responses.some((r) => JSON.stringify(r) === JSON.stringify(response)))
    op.responses.push(response);
  if (!op.web.includes(call.from)) op.web.push(call.from);
}

// Request bodies first, so a type sent back to the server is never pruned.
const bodies = new Map(calls.map((c) => [c, c.body ? schema(c.body, false) : null]));
for (const call of calls) {
  if (NOT_SERVER.some((p) => call.path.startsWith(p))) continue;
  const query = Object.fromEntries(
    [...call.query].map(([k, t]) => [k, schema(checker.getNonNullableType(t), false)])
  );
  add(
    { ...call, server: 'jellyfin' },
    query,
    bodies.get(call)!,
    call.response ? schema(call.response, true) : null
  );
}

for (const e of EXTERNAL) {
  const ref = (name: string | undefined, prune: boolean) =>
    name ? schema(typeOf(e.from, name), prune) : null;
  add(
    { method: e.method, path: e.path, server: e.server, address: false, from: e.from },
    Object.fromEntries((e.query ?? []).map((k) => [k, { type: 'string' }])),
    ref(e.body, false),
    ref(e.response, true)
  );
}

const ids = new Set<string>();
for (const op of operations.values()) {
  let id = op.operationId;
  if (ids.has(id)) id = `${op.server}${id[0].toUpperCase()}${id.slice(1)}`;
  for (let i = 2; ids.has(id); i++) id = `${op.operationId}${i}`;
  ids.add((op.operationId = id));
}

const ordered = [...operations.values()].sort((a, b) => a.operationId.localeCompare(b.operationId));
const openapi = {
  openapi: '3.1.0',
  info: { title: 'What the Werk web app asks of its servers', version: '1' },
  paths: {} as Record<string, Record<string, unknown>>,
  components: { schemas: Object.fromEntries(Object.entries(components).sort()) },
};
for (const op of ordered) {
  const key = op.server === 'jellyfin' ? op.path : `/${op.server}${op.path}`;
  // Callers that each name the part they read: together they are the answer.
  const object = (r: Schema) => (r.$ref ? components[r.$ref.split('/').at(-1)!]! : r);
  const names = (r: Schema) => Object.keys(object(r).properties ?? {});
  const fullest = [...op.responses].sort((a, b) => names(b).length - names(a).length)[0];
  const objects = op.responses.every((r) => names(r).length);
  if (fullest && objects)
    for (const r of op.responses)
      for (const [name, field] of Object.entries(object(r).properties!))
        object(fullest).properties![name] ??= field;
  const response =
    op.responses.length > 1 && !objects ? { anyOf: op.responses } : (fullest ?? null);
  if (response) op.responses = [response];
  openapi.paths[key] ??= {};
  openapi.paths[key][op.method] = {
    operationId: op.operationId,
    tags: [op.server],
    parameters: [
      ...[...op.path.matchAll(/\{([^}]*)\}/g)].map((m) => ({
        name: m[1],
        in: 'path',
        required: true,
        schema: { type: 'string' },
      })),
      ...Object.entries(op.query).map(([name, s]) => ({ name, in: 'query', schema: s })),
    ],
    ...(op.body && { requestBody: { content: { 'application/json': { schema: op.body } } } }),
    responses: {
      '200': response
        ? { description: 'OK', content: { 'application/json': { schema: response } } }
        : { description: op.address ? 'A file or stream' : 'Nothing read' },
    },
    'x-web': op.web,
    ...(op.method === 'ws' && { 'x-websocket': true }),
  };
}
const write = (name: string, value: unknown) =>
  writeFileSync(join(here, name), `${JSON.stringify(value, null, 1)}\n`);
write('openapi.json', openapi);

// ------------------------------------------------------------- server routes

const routeDir = join(root, 'packages/server/src/routes/jellyfin');
const routes: { method: string; path: string; file: string; used: boolean }[] = [];
for (const name of readdirSync(routeDir).filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts'))) {
  const source = ts.createSourceFile(name, readFileSync(join(routeDir, name), 'utf8'), ts.ScriptTarget.Latest, true);
  const constants = new Map<string, Ts.Expression>();
  walk(source, (n) => {
    if (ts.isVariableDeclaration(n) && ts.isIdentifier(n.name) && n.initializer)
      constants.set(n.name.text, n.initializer);
  });
  const texts = (e: Ts.Expression): string[] =>
    ts.isStringLiteralLike(e)
      ? [e.text]
      : ts.isSpreadElement(e)
        ? texts(e.expression)
        : ts.isArrayLiteralExpression(e)
        ? e.elements.flatMap(texts)
        : ts.isIdentifier(e) && constants.has(e.text)
          ? texts(constants.get(e.text)!)
          : [];
  walk(source, (n) => {
    if (!ts.isCallExpression(n) || !ts.isPropertyAccessExpression(n.expression)) return;
    const target = n.expression.expression.getText(source);
    const method = n.expression.name.text;
    if (!/router/i.test(target) || !['get', 'post', 'delete', 'put', 'all'].includes(method)) return;
    for (const path of texts(n.arguments[0]!)) routes.push({ method, path, file: name, used: false });
  });
}
const matches = (route: string, path: string) => {
  const pattern = route
    .slice(1)
    .split('/')
    .map((p) => (p.startsWith(':') || p.includes('{') ? '[^/]+' : p.replace(/[.*+?^$()|[\]\\]/g, '\\$&')))
    .join('/');
  return new RegExp(`^${pattern}/?$`, 'i').test(path.replace(/\{key\}/g, 'x/x').replace(/\{[^}]*\}/g, 'x'));
};
routes.push({ method: 'ws', path: '/socket', file: 'ws.ts', used: false });
const unrouted: string[] = [];
for (const op of ordered.filter((o) => o.server === 'jellyfin')) {
  const found = routes.filter(
    (r) => (r.method === op.method || r.method === 'all') && matches(r.path, op.path)
  );
  for (const r of found) r.used = true;
  if (!found.length) unrouted.push(`${op.method} ${op.path}`);
}
write('routes.json', {
  webCallsWithoutARoute: unrouted,
  neverCalledByTheWeb: routes.filter((r) => !r.used).map((r) => `${r.method} ${r.path} (${r.file})`),
});

// ------------------------------------------------------------------ gap map

/** `Type.Field` the web reads only for something a TV doesn't do, and why. */
const NOT_ON_TV: Record<string, string> = JSON.parse(readFileSync(join(here, 'not-on-tv.json'), 'utf8'));

const native = join(here, '..', 'crates');
const rust: string[] = [];
(function gather(dir: string) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (!['target', 'tests', 'werk-api'].includes(entry.name)) gather(path);
    } else if (/\.(rs|slint)$/.test(entry.name) && entry.name !== 'tests.rs') {
      rust.push(readFileSync(path, 'utf8').split('#[cfg(test)]')[0]);
    }
  }
})(native);
const allNative = rust.join('\n');
const snake = (name: string) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .toLowerCase();
const says = (text: string, name: string) =>
  text.includes(`"${name}"`) || text.includes(`"${name}=`) || new RegExp(`[?&]${name}=`).test(text);
const shows = (name: string) =>
  says(allNative, name) || new RegExp(`\\.${snake(name)}\\b`).test(allNative);

/** Every property name reachable from a schema. */
function fields(s: Schema | undefined, into: Set<string>, seen = new Set<string>()) {
  if (!s) return into;
  if (s.$ref) {
    const name = s.$ref.split('/').at(-1)!;
    if (!seen.has(name)) {
      seen.add(name);
      fields(components[name], into, seen);
    }
  }
  for (const [name, child] of Object.entries(s.properties ?? {})) {
    into.add(name);
    fields(child, into, seen);
  }
  fields(s.items, into, seen);
  fields(s.additionalProperties, into, seen);
  for (const child of s.anyOf ?? []) fields(child, into, seen);
  return into;
}

/** Native sources with their named string constants written into the paths. */
const written = rust.map((text) => {
  for (const [, name, value] of text.matchAll(/const (\w+): &str = "([^"]*)"/g))
    text = text.replaceAll(`{${name}}`, value!);
  return text;
});

/**
 * The files that make a call: a quoted path with the same pieces. A piece the
 * native code fills in as it goes counts when the file names its value.
 */
function called(path: string) {
  const escape = (p: string) => p.replace(/[.*+?^$()|[\]\\]/g, '\\$&');
  const words: string[] = [];
  const pattern = '/' + path
    .slice(1)
    .split('/')
    .map((segment) => {
      // A piece the web fills in, whole or with an ending such as `.jpg`.
      const filled = /^\{[^}]*\}(\.\w+)?$/.exec(segment);
      if (filled) return `(?:\\{[^}]*\\}|[^"/?]+)${filled[1] ? `\\${filled[1]}` : ''}`;
      words.push(segment);
      return `(?:${escape(segment)}|(\\{[^}]*\\}))`;
    })
    .join('/');
  return written.filter((text) =>
    [...text.matchAll(new RegExp(`${pattern}(?=["?{])`, 'gi'))].some((found) =>
      found.slice(1).every((filled, i) => !filled || new RegExp(`["':]${words[i]}"`).test(text))
    )
  );
}

const PAGES: [RegExp, string][] = [
  [/^\/(party|SyncPlay)|Sessions\/\{[^}]*\}\/(Playing|Command)|Capabilities/i, 'Devices and party'],
  [/PlaybackInfo|Sessions\/Playing|MediaSegments|LiveStreams|Videos|Subtitles|ActiveEncodings|ChooseFile|Audio/i, 'Playback'],
  [/Search|Genres|Suggestions/i, 'Search and discover'],
  [/LiveTv|Werk\/Sports/i, 'Live and sports'],
  [/Playlists|History|PlayedItems|PlayedUpTo|FavoriteItems|Rating/i, 'History and playlists'],
  [/Persons|Similar|Shows\/\{|Items\/\{/i, 'Title and people'],
  [/Items|Shows|UserViews/i, 'Home and browse'],
];
const page = (op: Operation) =>
  op.server === 'community' ? 'Account and settings'
  : op.server === 'party' || op.server === 'pairing' ? 'Devices and party'
  : (PAGES.find(([p]) => p.test(op.path))?.[1] ?? 'Account and settings');

/** A query option or body field of one call that native needs no equal of. */
const accounted = (op: Operation, name: string) =>
  !!NOT_ON_TV[`${op.method.toUpperCase()} ${op.path} ${name}`] ||
  !!NOT_ON_TV[`${op.method.toUpperCase()} ${op.path} *`];

const gaps = ordered.filter((op) => !NOT_ON_TV[`${op.method.toUpperCase()} ${op.path}`]).map((op) => {
  const files = called(op.path);
  const here = files.join('\n');
  const wanted = new Set<string>();
  for (const r of op.responses) fields(r, wanted);
  const sent = fields(op.body ?? undefined, new Set<string>());
  return {
    operation: op.operationId,
    method: op.method.toUpperCase(),
    path: op.path,
    server: op.server,
    page: page(op),
    web: op.web,
    native: {
      called: files.length > 0,
      queryMissing: files.length ? Object.keys(op.query).filter(
            (k) => !accounted(op, k) && !new RegExp(`"${k}["=]|[?&]${k}=`, 'i').test(here)
          ) : Object.keys(op.query),
      bodyMissing: [...sent]
        .filter((f) => !shows(f) && !accounted(op, f))
        .sort(),
      fieldsMissing: [...wanted]
        .filter((f) => !shows(f) && !Object.keys(NOT_ON_TV).some((key) => key.endsWith(`.${f}`)))
        .sort(),
      fieldsRead: [...wanted].filter(shows).length,
      fieldsTotal: wanted.size,
    },
  };
});
const types = Object.entries(components)
  .map(([name, s]) => ({
    type: name,
    missing: Object.keys(s.properties ?? {})
      .filter(
        (f) => !shows(f) && !NOT_ON_TV[`${name}.${f}`] && (readers.get(name)?.get(f)?.length ?? 1)
      )
      .map((f) => ({ field: f, web: readers.get(name)?.get(f) ?? [] })),
  }))
  .filter((t) => t.missing.length);
write('gaps.json', { operations: gaps, types });

const open = gaps.filter(
  (g) => !g.native.called || g.native.queryMissing.length || g.native.bodyMissing.length || g.native.fieldsMissing.length
);
const sum = (f: (g: (typeof gaps)[number]) => number) => gaps.reduce((a, g) => a + f(g), 0);
const lines = [
  '# What the native app still lacks against the web app',
  '',
  'Generated by `extract.ts`; do not edit. Fields are matched by name.',
  '',
  `- Calls the web makes: ${gaps.length}; not made natively: ${gaps.filter((g) => !g.native.called).length}`,
  `- Query options not sent: ${sum((g) => (g.native.called ? g.native.queryMissing.length : 0))}`,
  `- Body fields not sent: ${sum((g) => (g.native.called ? g.native.bodyMissing.length : 0))}`,
  `- Returned fields the web reads and native doesn't: ${new Set(gaps.flatMap((g) => g.native.fieldsMissing)).size} distinct`,
  `- Calls with any gap: ${open.length}`,
];
lines.push('', '# Fields the web reads and native does not, by type');
for (const t of types) {
  lines.push('', `## ${t.type}`, '');
  for (const f of t.missing)
    lines.push(`- \`${f.field}\` — ${f.web.slice(0, 3).join(', ') || "the server's extension"}`);
}
lines.push('', '# Calls, by page');
for (const name of [...new Set(open.map((g) => g.page))].sort()) {
  lines.push('', `## ${name}`, '');
  for (const g of open.filter((o) => o.page === name)) {
    const parts = [
      !g.native.called && 'not called',
      g.native.called && g.native.queryMissing.length && `query: ${g.native.queryMissing.join(', ')}`,
      g.native.bodyMissing.length && `body: ${g.native.bodyMissing.join(', ')}`,
      g.native.fieldsMissing.length && `${g.native.fieldsMissing.length} of ${g.native.fieldsTotal} fields (see by type)`,
    ].filter(Boolean);
    lines.push(`- \`${g.method} ${g.path}\` — ${parts.join('; ')}`);
  }
}
writeFileSync(join(here, 'GAPS.md'), `${lines.join('\n')}\n`);

console.log(lines.slice(4, 10).join('\n'));
console.log(`schemas ${Object.keys(components).length}, unrouted ${unrouted.length}, routes unused ${routes.filter((r) => !r.used).length}/${routes.length}`);
if (problems.length) console.log(`PROBLEMS:\n${[...new Set(problems)].join('\n')}`);

