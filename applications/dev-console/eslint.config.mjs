import { defineConfig, globalIgnores } from "eslint/config";
import js from "@eslint/js";
import next from "@next/eslint-plugin-next";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import ts from "typescript-eslint";

export default defineConfig([
  globalIgnores([".next/**", ".npm-cache/**", "next-env.d.ts", "playwright-report/**", "test-results/**", "artifacts/**"]),
  js.configs.recommended,
  { files: ["**/*.mjs"], languageOptions: { globals: { ...globals.node, ...globals.browser } } },
  {
    files: ["**/*.{ts,tsx}"],
    extends: [ts.configs.recommended, next.configs["core-web-vitals"], reactHooks.configs.flat.recommended],
  },
]);
