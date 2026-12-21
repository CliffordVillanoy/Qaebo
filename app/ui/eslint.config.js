import js from '@eslint/js';
import tseslint from 'typescript-eslint';

export default tseslint.config(
  { ignores: ['dist/', 'node_modules/', 'test-results/', 'playwright-report/'] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ['**/*.mjs'],
    // Node scripts use only these two globals, so no extra `globals` package is needed.
    languageOptions: { globals: { console: 'readonly', URL: 'readonly' } },
  },
  {
    rules: {
      // Rest-omit idiom `({ a: _a, ...rest })` and `_`-prefixed params are intentional.
      '@typescript-eslint/no-unused-vars': ['error', { ignoreRestSiblings: true, argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
    },
  },
);
