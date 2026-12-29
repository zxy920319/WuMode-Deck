// Compare complete Windows path segments, including verbatim paths from Rust.
export function normalizedPath(value: string) {
  return (value || "").replace(/^\\\\\?\\/, "").replaceAll("/", "\\").replace(/\\+$/, "").toLowerCase();
}
export function containsPath(root: string, value: string) {
  const parent = normalizedPath(root);
  const child = normalizedPath(value);
  return !!parent && (child === parent || child.startsWith(parent + "\\"));
}
export function intersects(a: string, b: string) {
  return containsPath(a,b) || containsPath(b,a);
}
export function distinctPaths<T extends {path:string}>(rows: T[]): T[] {
  const paths = new Set(rows.map(r=>normalizedPath(r.path)));
  const seen = new Set<string>();
  return rows.filter(r=>{
    const key = normalizedPath(r.path);
    if (!key || seen.has(key)) return false;
    seen.add(key);
    for(let i=key.lastIndexOf("\\");i>0;i=key.lastIndexOf("\\",i-1))
      if(paths.has(key.slice(0,i))) return false;
    return true;
  });
}
export const cleanupSize = (n: number) =>
  n < 1024
    ? n + " B"
    : n < 1048576
      ? (n / 1024).toFixed(1) + " KiB"
      : n < 1073741824
        ? (n / 1048576).toFixed(1) + " MiB"
        : (n / 1073741824).toFixed(1) + " GiB";
