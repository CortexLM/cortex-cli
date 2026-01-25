import js from "@eslint/js";
import tseslint from "typescript-eslint";
import solid from "eslint-plugin-solid/configs/typescript";
import { boundariesConfig } from "../../eslint.config.mjs";

export default [
  js.configs.recommended,
  ...tseslint.configs.recommended,
  solid,
  boundariesConfig,
  {
    ignores: ["node_modules/**", "dist/**", "src-tauri/**"],
  },
  {
    files: ["**/*.ts", "**/*.tsx"],
    rules: {
      "@typescript-eslint/no-unused-vars": ["warn", { argsIgnorePattern: "^_" }],
      "@typescript-eslint/no-explicit-any": "warn",
    },
  },
];
