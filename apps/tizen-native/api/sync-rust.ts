// Generates `crates/werk-api/src/sync_generated.rs` from `api/sync-openapi.json` (Werk Sync OpenAPI 3.1).
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(here, 'sync-openapi.json'), 'utf8'));
type Schema = any;

const HTTP_METHODS = new Set(['get', 'post', 'delete', 'put', 'patch']);
const KEYWORDS = new Set([
  'type', 'ref', 'match', 'mod', 'move', 'fn', 'in', 'use', 'where',
  'loop', 'static', 'final', 'box', 'priv', 'yield', 'try', 'gen',
  'abstract', 'override',
]);

const snake = (name: string) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .replace(/[^A-Za-z0-9]+/g, '_')
    .toLowerCase();

const ident = (name: string) => {
  const s = snake(name).replace(/^(\d)/, '_$1');
  return KEYWORDS.has(s) ? `r#${s}` : s;
};

const pascal = (name: string) =>
  name
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join('');

const structs = new Map<string, string>();

function rustType(s: Schema, name: string): { ty: string; nullable: boolean } {
  if (!s) return { ty: 'Value', nullable: false };

  // Handle OpenAPI 3.1 primitive nullable arrays: `type: ["string", "null"]`
  if (Array.isArray(s.type)) {
    const nullable = s.type.includes('null');
    const nonNull = s.type.find((t: string) => t !== 'null') ?? 'object';
    const base = rustType({ ...s, type: nonNull }, name);
    return { ty: base.ty, nullable };
  }

  if (s.$ref) {
    const target = s.$ref.split('/').at(-1) as string;
    const refSchema = spec.components?.schemas?.[target];
    if (refSchema) return rustType(refSchema, pascal(target));
    return { ty: 'Value', nullable: false };
  }

  if (s.enum && Array.isArray(s.enum) && s.enum.every((v: unknown) => typeof v === 'string')) {
    return { ty: 'String', nullable: false };
  }

  if (s.anyOf || s.oneOf) {
    return { ty: 'Value', nullable: false };
  }

  switch (s.type) {
    case 'string':
      return { ty: 'String', nullable: false };
    case 'boolean':
      return { ty: 'bool', nullable: false };
    case 'integer':
      return { ty: 'i64', nullable: false };
    case 'number':
      return { ty: 'f64', nullable: false };
    case 'array': {
      const inner = rustType(s.items, `${name}Item`);
      return { ty: `Vec<${inner.ty}>`, nullable: false };
    }
    case 'object': {
      if (s.properties && Object.keys(s.properties).length > 0) {
        declareStruct(name, s);
        return { ty: name, nullable: false };
      }
      if (s.additionalProperties === true) {
        return { ty: 'BTreeMap<String, Value>', nullable: false };
      }
      if (s.additionalProperties && typeof s.additionalProperties === 'object') {
        const val = rustType(s.additionalProperties, `${name}Value`);
        return { ty: `BTreeMap<String, ${val.ty}>`, nullable: false };
      }
      return { ty: 'Value', nullable: false };
    }
    default:
      return { ty: 'Value', nullable: false };
  }
}

function declareStruct(name: string, s: Schema) {
  if (structs.has(name)) return;
  structs.set(name, '');
  const required = new Set<string>(s.required ?? []);
  const lines: string[] = [];

  for (const [wire, prop] of Object.entries<Schema>(s.properties ?? {})) {
    const field = ident(wire);
    const { ty, nullable } = rustType(prop, `${name}${pascal(wire)}`);
    const isOptional = nullable || !required.has(wire);
    if (isOptional) {
      lines.push(
        `    #[serde(rename = ${JSON.stringify(wire)}, skip_serializing_if = "Option::is_none")]\n    pub ${field}: Option<${ty}>,`,
      );
    } else {
      lines.push(
        `    #[serde(rename = ${JSON.stringify(wire)})]\n    pub ${field}: ${ty},`,
      );
    }
  }

  structs.set(
    name,
    `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]\n#[serde(default)]\npub struct ${name} {\n${lines.join('\n')}\n}\n`,
  );
}

const functions: string[] = [];
for (const [path, methods] of Object.entries<any>(spec.paths ?? {})) {
  for (const [method, op] of Object.entries<any>(methods)) {
    if (!HTTP_METHODS.has(method.toLowerCase())) continue;
    const opName = ident(op.operationId ?? `${method}_${path}`);
    const OpType = pascal(op.operationId ?? `${method}_${path}`);

    const params = op.parameters ?? [];
    const inPath = params.filter((p: any) => p.in === 'path');
    const inQuery = params.filter((p: any) => p.in === 'query');

    const okStatus = op.responses?.['200'] ? '200' : op.responses?.['201'] ? '201' : null;
    const okSchema = okStatus
      ? op.responses[okStatus]?.content?.['application/json']?.schema
      : null;
    const responseType = okSchema ? rustType(okSchema, `${OpType}Response`).ty : 'Value';

    const bodySchema = op.requestBody?.content?.['application/json']?.schema;
    const bodyType = bodySchema ? rustType(bodySchema, `${OpType}Request`).ty : null;

    const args: string[] = [];
    for (const p of inPath) args.push(`${ident(p.name)}: &str`);
    let queryExpr = 'Vec::new()';
    if (inQuery.length > 0) {
      const qFields: string[] = [];
      const qPushes: string[] = [];
      for (const p of inQuery) {
        const f = ident(p.name);
        const { ty } = rustType(p.schema, `${OpType}${pascal(p.name)}`);
        qFields.push(`    pub ${f}: Option<${ty}>,`);
        qPushes.push(
          `        if let Some(v) = &self.${f} { out.push((${JSON.stringify(p.name)}, v.to_string())); }`,
        );
      }
      structs.set(
        `${OpType}Query`,
        `#[derive(Debug, Clone, Default, PartialEq)]\npub struct ${OpType}Query {\n${qFields.join('\n')}\n}\n\nimpl ${OpType}Query {\n    fn pairs(&self) -> Vec<(&'static str, String)> {\n        let mut out = Vec::new();\n${qPushes.join('\n')}\n        out\n    }\n}\n`,
      );
      args.push(`query: &${OpType}Query`);
      queryExpr = 'query.pairs()';
    }
    if (bodyType) args.push(`body: &${bodyType}`);

    let template = path;
    const holes: string[] = [];
    for (const p of inPath) {
      template = template.replace(`{${p.name}}`, '{}');
      holes.push(`segment(${ident(p.name)})`);
    }
    const addr = holes.length
      ? `format!(${JSON.stringify(template)}, ${holes.join(', ')})`
      : `${JSON.stringify(path)}.to_owned()`;

    const methodEnum =
      method === 'get' ? 'Get' : method === 'post' ? 'Post' : 'Delete';

    functions.push(
      `/// \`${method.toUpperCase()} ${path}\`\npub fn ${opName}(${args.join(', ')}) -> Request<${responseType}> {\n    Request::new(Method::${methodEnum}, ${addr}, ${queryExpr}, ${bodyType ? 'json(body)' : 'None'})\n}\n`,
    );
  }
}

const outPath = join(here, '../crates/werk-api/src/sync_generated.rs');
writeFileSync(
  outPath,
  `// Generated by \`api/sync-rust.ts\` from \`api/sync-openapi.json\`; do not edit.\n\nuse std::collections::BTreeMap;\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::Value;\n\nuse crate::{Method, Request, json, segment};\n\n${[...structs.values()].join('\n')}\n${functions.join('\n')}`,
);
console.log(`Generated ${structs.size} types and ${functions.length} calls -> ${outPath}`);
