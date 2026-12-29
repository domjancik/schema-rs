// Check the remote directly. A cached origin/main can itself be stale.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const cwd = fileURLToPath(new URL('../../', import.meta.url));
const git = (...args) => execFileSync('git', args, {
  cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'],
}).trim();

try {
  const main = git('ls-remote', '--exit-code', 'origin', 'refs/heads/main').split(/\s+/)[0];
  if (!/^[0-9a-f]{40}$/.test(main)) throw new Error('Missing origin/main revision');
  const head = git('rev-parse', 'HEAD');
  git('merge-base', '--is-ancestor', main, head);
  console.log(`HEAD ${head} includes origin/main ${main}`);
} catch {
  console.error('Cannot confirm latest main in this checkout. Check the connection, fetch origin and reconcile the branch before continuing.');
  process.exitCode = 1;
}
