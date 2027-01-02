// Draws docs/diagrams/*.d2 into the .svg files next to them. Both are committed, because GitHub
// shows the pictures but can't draw D2.
//
//   node scripts/diagrams.mjs           draws them all
//   node scripts/diagrams.mjs --check   fails if a committed picture doesn't match its source
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

import { D2 } from '@d2lang/d2';

const dir = fileURLToPath(new URL('../../docs/diagrams/', import.meta.url));
const check = process.argv.includes('--check');

const files = {};
for (const name of (await readdir(dir)).filter((file) => file.endsWith('.d2'))) {
  files[name] = await readFile(dir + name, 'utf8');
}

const outdated = [];
const d2 = new D2();
try {
  for (const inputPath of Object.keys(files).filter((name) => name !== 'theme.d2').sort()) {
    const picture = inputPath.replace(/\.d2$/, '.svg');
    const svg = await d2.renderSVG({ fs: files, inputPath });
    const committed = await readFile(dir + picture, 'utf8').catch(() => '');
    if (svg === committed) continue;
    outdated.push(picture);
    if (!check) await writeFile(dir + picture, svg);
  }
} finally {
  await d2.dispose();
}

if (check && outdated.length > 0) {
  console.error(`Not up to date: ${outdated.join(', ')}. Run \`npm run diagrams\` and commit the result.`);
  process.exitCode = 1;
} else {
  console.log(outdated.length > 0 ? `Drew ${outdated.join(', ')}` : 'All diagrams are up to date');
}
