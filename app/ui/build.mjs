// Zero-dependency build: strips TypeScript types (Node built-in) and copies static files into dist/.
import { stripTypeScriptTypes } from 'node:module';
import { readdirSync, readFileSync, writeFileSync, mkdirSync, cpSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = dirname(fileURLToPath(import.meta.url));
const out = join(root, 'dist');
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
for (const f of readdirSync(join(root, 'src')).filter((f) => f.endsWith('.ts'))) {
  const js = stripTypeScriptTypes(readFileSync(join(root, 'src', f), 'utf8'), { mode: 'strip' });
  writeFileSync(join(out, f.replace(/\.ts$/, '.js')), js);
}
cpSync(join(root, 'public'), join(out, 'public'), { recursive: true });
cpSync(join(root, 'index.html'), join(out, 'index.html'));
cpSync(join(root, 'styles.css'), join(out, 'styles.css'));
cpSync(join(root, '..', '..', 'design', 'tokens', 'tokens.css'), join(out, 'tokens.css'));
console.log('built ->', out);
