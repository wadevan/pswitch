#!/usr/bin/env node
const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');

const platform = process.platform;
const arch = process.arch;

const platformMap = {
  'darwin-arm64': 'pswitch-darwin-arm64',
  'darwin-x64': 'pswitch-darwin-x64',
  'linux-arm64': 'pswitch-linux-arm64',
  'linux-x64': 'pswitch-linux-x64',
  'win32-x64': 'pswitch-win32-x64',
  'win32-arm64': 'pswitch-win32-arm64',
};

const pkgName = platformMap[`${platform}-${arch}`];
if (!pkgName) {
  console.error(`pswitch: Unsupported platform ${platform}-${arch}`);
  process.exit(1);
}

let binPath;
try {
  const pkgDir = path.dirname(require.resolve(`${pkgName}/package.json`));
  const pkgJson = JSON.parse(fs.readFileSync(path.join(pkgDir, 'package.json'), 'utf8'));
  const binEntry = pkgJson.bin || pkgJson.binary?.bin_path;
  if (typeof binEntry === 'string') {
    binPath = path.join(pkgDir, binEntry);
  } else if (typeof binEntry === 'object') {
    binPath = path.join(pkgDir, binEntry[Object.keys(binEntry)[0]]);
  }
} catch (e) {
  console.error(`pswitch: Could not find binary package "${pkgName}". Is it installed?`);
  process.exit(1);
}

if (!binPath || !fs.existsSync(binPath)) {
  console.error(`pswitch: Binary not found at ${binPath}`);
  process.exit(1);
}

const env = { ...process.env };
env.PSWITCH_MANAGED_BY_NPM = '1';

const child = spawn(binPath, process.argv.slice(2), { stdio: 'inherit', env });
child.on('exit', (code) => process.exit(code || 0));
process.on('SIGINT', () => child.kill('SIGINT'));
process.on('SIGTERM', () => child.kill('SIGTERM'));
process.on('SIGHUP', () => child.kill('SIGHUP'));
