/**
 * The running build's identity, for the side menu to show and for bug reports to quote
 * (design.md §15.1). Inlined at build time by vite.config.ts from version.txt, which only an
 * image build writes, so every value here can be empty: a local build has a commit but no
 * version, and a build with no git has neither. Nothing invents a placeholder version.
 */

/** The short form: `v0.3.42` for a release, the bare commit for a local build, or '' (show nothing). */
export function versionLabel(version: string, commit: string): string {
  return version ? `v${version}` : commit;
}

/** The long form, for the tooltip and the copy button: `v0.3.42 (a1b2c3d)`. */
export function fullVersionLabel(version: string, commit: string): string {
  return [version && `v${version}`, commit && `(${commit})`].filter(Boolean).join(' ');
}

/** The released version, e.g. `0.3.42`. Empty outside an image build. */
export const APP_VERSION = __APP_VERSION__;
/** The commit the bundle was built from (short SHA). Empty if unknown. */
export const BUILD_ID = __BUILD_ID__;
export const VERSION_LABEL = versionLabel(APP_VERSION, BUILD_ID);
export const FULL_VERSION_LABEL = fullVersionLabel(APP_VERSION, BUILD_ID);
