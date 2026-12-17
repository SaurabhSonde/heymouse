/**
 * A version is a beta when it's below 1.0.0 (0.1.0) or carries a pre-release
 * suffix (1.2.0-beta.1). The sidebar and Settings then show a "Beta" label next
 * to the version, and the GitHub release for its tag is a pre-release. A plain
 * 1.0.0 or later has no label, so going stable is only a version change (see
 * packaging/README.md).
 */
export function stageOf(version: string): string {
  if (!version) return "";
  const major = Number.parseInt(version.split(".")[0] ?? "", 10);
  return version.includes("-") || (Number.isFinite(major) && major < 1) ? "Beta" : "";
}
