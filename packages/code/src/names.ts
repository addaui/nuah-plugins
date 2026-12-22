/** Common names people and models give a language, and the one highlight.js knows it by. */
const ALIASES: Record<string, string> = {
  js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript", node: "javascript",
  ts: "typescript", tsx: "typescript",
  py: "python", python3: "python",
  htm: "html", xhtml: "html", svg: "xml", vue: "html",
  sh: "bash", shell: "bash", zsh: "bash", console: "bash", fish: "bash",
  rs: "rust", golang: "go", kt: "kotlin",
  "c++": "cpp", cc: "cpp", cxx: "cpp", hpp: "cpp", h: "c",
  "c#": "csharp", cs: "csharp",
  rb: "ruby", yml: "yaml", md: "markdown", patch: "diff",
  docker: "dockerfile", ps1: "powershell", pwsh: "powershell",
  text: "text", txt: "text", plain: "text", plaintext: "text",
  toml: "ini", jsonc: "json", json5: "json",
};

/** A language's own name: lower case, with a short or common name turned into the real one. Empty stays empty. */
export const canonical = (name: string): string => {
  const n = name.trim().toLowerCase();
  return ALIASES[n] ?? n;
};
