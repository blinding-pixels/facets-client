export type ConfiguredBaseUrlRefusal = "CrLf" | "Parse" | "Scheme" | "Username" | "Password" | "Query" | "Fragment";

const loopbackHosts = new Set(["localhost", "127.0.0.1", "[::1]"]);

export const validateConfiguredBaseUrl = (value: unknown, allowInsecureHttp: boolean): URL | ConfiguredBaseUrlRefusal => {
  if (typeof value !== "string") return "Parse";
  if (/[\r\n]/.test(value)) return "CrLf";
  let url: URL;
  try {
    url = new URL(value.trim().replace(/\/+$/, ""));
  } catch {
    return "Parse";
  }
  if (url.protocol !== "https:" && !(allowInsecureHttp && url.protocol === "http:" && loopbackHosts.has(url.hostname))) return "Scheme";
  if (url.username) return "Username";
  if (url.password) return "Password";
  if (url.href.split("#")[0].includes("?")) return "Query";
  if (url.href.includes("#")) return "Fragment";
  return url;
};

export const validateConfiguredOrigin = (value: unknown, allowInsecureHttp: boolean): URL | ConfiguredBaseUrlRefusal | "Path" => {
  const url = validateConfiguredBaseUrl(value, allowInsecureHttp);
  return url instanceof URL && url.pathname !== "/" ? "Path" : url;
};
