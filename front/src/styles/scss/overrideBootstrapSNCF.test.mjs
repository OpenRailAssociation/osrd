// Regression test for #19752: dropdown item icons and text must be vertically centered.
// Run with: node --test front/src/styles/scss/overrideBootstrapSNCF.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const scss = readFileSync(
  fileURLToPath(new URL('./_overrideBootstrapSNCF.scss', import.meta.url)),
  'utf8'
);

test('dropdown item children are flex-centered vertically', () => {
  const itemStart = scss.indexOf('li.dropdown-item {');
  assert.notEqual(itemStart, -1, 'li.dropdown-item rule not found');
  const childStart = scss.indexOf('> * {', itemStart);
  assert.notEqual(childStart, -1, 'li.dropdown-item > * rule not found');
  const block = scss.slice(childStart, scss.indexOf('}', childStart));

  assert.match(block, /display:\s*flex;/, 'dropdown item children must use display: flex');
  assert.match(block, /align-items:\s*center;/, 'dropdown item children must use align-items: center');
});
