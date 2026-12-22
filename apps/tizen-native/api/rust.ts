// Writes `crates/werk-api/src/generated.rs` from `openapi.json`.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(here, 'openapi.json'), 'utf8'));
type Schema = any;
const components: Record<string, Schema> = spec.components.schemas;

const snake = (name: string) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .replace(/[^A-Za-z0-9]+/g, '_')
    .toLowerCase();
const KEYWORDS = new Set(['type', 'ref', 'match', 'mod', 'move', 'fn', 'in', 'use', 'where', 'loop', 'static', 'final', 'box', 'priv', 'yield', 'try', 'gen', 'abstract', 'override']);
const ident = (name: string) => {
  const s = snake(name).replace(/^(\d)/, '_$1');
  return KEYWORDS.has(s) ? `r#${s}` : ['self', 'super', 'crate'].includes(s) ? `${s}_` : s;
};
const pascal = (name: string) =>
  name
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join('');
/** JavaScript has one number type; the server's whole ones go by their names. */
const whole = (name: string) =>
  /(Ticks|Count|Number|Index|Width|Height|Year|Age|Size|Bitrate|Channels|Limit|Position|Duration|At|Ms|Season|Episode|Round|Cursor|Score)$/i.test(name) &&
  !/Rating|Percentage|Aspect|Rate$/i.test(name);

const refName = (s: Schema) => s.$ref.split('/').at(-1) as string;

/** Whether `from` can contain `to` without a list in between. */
function contains(from: string, to: string, seen = new Set<string>()): boolean {
  if (seen.has(from)) return false;
  seen.add(from);
  const direct = (s: Schema): string[] =>
    !s ? [] : s.$ref ? [refName(s)] : Object.values<Schema>(s.properties ?? {}).flatMap(direct);
  return Object.values<Schema>(components[from]?.properties ?? {})
    .flatMap(direct)
    .some((n) => n === to || contains(n, to, seen));
}

const structs = new Map<string, string>();

/** Types the app sends: what they leave unset must stay unsent. */
const sent = new Set<string>();
function markSent(s: Schema | undefined) {
  if (!s) return;
  if (s.$ref && !sent.has(pascal(refName(s)))) {
    sent.add(pascal(refName(s)));
    markSent(components[refName(s)]);
  }
  Object.values<Schema>(s.properties ?? {}).forEach(markSent);
  markSent(s.items);
  s.anyOf?.forEach(markSent);
}
for (const methods of Object.values<any>(spec.paths))
  for (const op of Object.values<any>(methods)) markSent(op.requestBody?.content['application/json'].schema);

/** What every answer carries, so it needn't be unwrapped everywhere. */
const ALWAYS: Record<string, Record<string, string>> = {
  BaseItemDto: { Id: 'String' },
  UserItemDataDto: { Played: 'bool', IsFavorite: 'bool' },
};
/** Names Rust code reads better under. */
const RENAMED: Record<string, string> = { Type: 'kind' };
/** What the app adds to items it makes itself: cards for channels and matches. */
const OWN: Record<string, string[]> = {
  BaseItemDtoAiostreams: ['    #[serde(skip_serializing_if = "Option::is_none")]\n    pub live: Option<Value>,'],
};

/** The Rust type of `s`, declaring a struct for an object written inline. */
function type(s: Schema, name: string, field: string, owner?: string): string {
  if (!s) return 'Value';
  if (s.$ref) {
    const target = refName(s);
    if (!components[target].properties) return type(components[target], pascal(target), field);
    const cyclic = owner && (target === owner || contains(target, owner));
    return cyclic ? `Box<${pascal(target)}>` : pascal(target);
  }
  if (s.anyOf) return 'Value';
  switch (s.type) {
    case 'string':
      return 'String';
    case 'boolean':
      return 'bool';
    case 'number':
      return whole(field) ? 'i64' : 'f64';
    case 'array':
      return `Vec<${type(s.items, name, field)}>`;
    case 'object':
      if (s.additionalProperties)
        return `BTreeMap<String, ${type(s.additionalProperties, name, field)}>`;
      if (s.properties) {
        declare(name, s);
        return name;
      }
      return 'Value';
    default:
      return 'Value';
  }
}

function declare(name: string, s: Schema, owner?: string) {
  if (structs.has(name)) return;
  structs.set(name, '');
  const used = new Set<string>();
  const fields = Object.entries<Schema>(s.properties ?? {}).map(([wire, child]) => {
    let field = RENAMED[wire] ?? ident(wire);
    while (used.has(field)) field = `${field}_`;
    used.add(field);
    const inner = type(child, name + pascal(wire), wire, owner);
    const rename = `rename = ${JSON.stringify(wire)}`;
    const plain = ALWAYS[name]?.[wire] ?? (!sent.has(name) && /^(Vec|BTreeMap)</.test(inner) ? inner : null);
    return plain
      ? `    #[serde(${rename}, deserialize_with = "or_default")]\n    pub ${field}: ${plain},`
      : `    #[serde(${rename}, skip_serializing_if = "Option::is_none")]\n    pub ${field}: Option<${inner}>,`;
  });
  fields.push(...(OWN[name] ?? []));
  structs.set(
    name,
    `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]\n#[serde(default)]\npub struct ${name} {\n${fields.join('\n')}\n}\n`
  );
}

for (const [name, s] of Object.entries(components))
  if (s.properties) declare(pascal(name), s, name);

const functions: string[] = [];
for (const [path, methods] of Object.entries<any>(spec.paths))
  for (const [method, op] of Object.entries<any>(methods)) {
    if (op.tags[0] !== 'jellyfin' || op['x-websocket']) continue;
    const name = ident(op.operationId);
    const Name = pascal(op.operationId);
    const inPath = op.parameters.filter((p: any) => p.in === 'path');
    const inQuery = op.parameters.filter((p: any) => p.in === 'query');
    const answer = op.responses['200'].content?.['application/json']?.schema;
    const response = answer ? type(answer, `${Name}Response`, 'Response') : '()';
    const bodySchema = op.requestBody?.content['application/json'].schema;
    const body = bodySchema ? type(bodySchema, `${Name}Body`, 'Body') : null;

    const args = inPath.map((p: any) => `${ident(p.name)}: &str`);
    let query = 'Vec::new()';
    if (inQuery.length) {
      const fields: string[] = [];
      const pushes: string[] = [];
      for (const p of inQuery) {
        const field = ident(p.name);
        const s = p.schema.$ref ? components[refName(p.schema)] : p.schema;
        const list = s?.type === 'array';
        const scalar = list ? null : s?.type === 'boolean' ? 'bool' : s?.type === 'number' ? (whole(p.name) ? 'i64' : 'f64') : 'String';
        fields.push(`    pub ${field}: ${list ? 'Vec<String>' : `Option<${scalar}>`},`);
        pushes.push(
          list
            ? `        if !self.${field}.is_empty() {\n            out.push((${JSON.stringify(p.name)}, self.${field}.join(",")));\n        }`
            : `        if let Some(v) = &self.${field} {\n            out.push((${JSON.stringify(p.name)}, v.to_string()));\n        }`
        );
      }
      structs.set(
        `${Name}Query`,
        `#[derive(Debug, Clone, Default, PartialEq)]\npub struct ${Name}Query {\n${fields.join('\n')}\n}\n\nimpl ${Name}Query {\n    fn pairs(&self) -> Vec<(&'static str, String)> {\n        let mut out = Vec::new();\n${pushes.join('\n')}\n        out\n    }\n}\n`
      );
      args.push(`query: &${Name}Query`);
      query = 'query.pairs()';
    }
    if (body) args.push(`body: &${body}`);

    let template = path;
    const holes: string[] = [];
    for (const p of inPath) {
      template = template.replace(`{${p.name}}`, '{}');
      holes.push(`segment(${ident(p.name)})`);
    }
    const address = holes.length
      ? `format!(${JSON.stringify(template)}, ${holes.join(', ')})`
      : `${JSON.stringify(path)}.to_owned()`;
    functions.push(
      `/// \`${method.toUpperCase()} ${path}\`\npub fn ${name}(${args.join(', ')}) -> Request<${response}> {\n    Request::new(Method::${pascal(method)}, ${address}, ${query}, ${body ? 'json(body)' : 'None'})\n}\n`
    );
  }

writeFileSync(
  join(here, '../crates/werk-api/src/generated.rs'),
  `// Generated by \`api/rust.ts\` from \`api/openapi.json\`; do not edit.\n\nuse std::collections::BTreeMap;\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::Value;\n\nuse crate::{Method, Request, json, or_default, segment};\n\n${[...structs.values()].join('\n')}\n${functions.join('\n')}`
);
console.log(`${structs.size} types, ${functions.length} calls`);
