export class ReleaseError extends Error {
	constructor(message: string) {
		super(message);
		this.name = "ReleaseError";
	}
}

export function currentVersion(tauriConfContents: string): string {
	return JSON.parse(tauriConfContents).version;
}

// Anchored so a trailing shell metacharacter or extra segment ("1.0.0foo",
// `1.0.0"; rm -rf ~`) fails the match. A version matching this shape is safe to
// splice into the justfile's `git commit` and `git tag` arguments unquoted, since
// it can hold no shell metacharacter.
const VERSION_SHAPE = /^(\d+)\.(\d+)\.(\d+)$/;

interface Version {
	readonly major: number;
	readonly minor: number;
	readonly patch: number;
}

function versionOf(version: string): Version {
	const numbers = VERSION_SHAPE.exec(version);
	if (!numbers) {
		throw new ReleaseError(`"${version}" is not a valid x.y.z version`);
	}

	return {
		major: Number(numbers[1]),
		minor: Number(numbers[2]),
		patch: Number(numbers[3]),
	};
}

function order(a: string, b: string): number {
	const left = versionOf(a);
	const right = versionOf(b);

	return (
		left.major - right.major ||
		left.minor - right.minor ||
		left.patch - right.patch
	);
}

// The manifest can fall behind the tags, and a version checked against it alone
// could then be older than one already released.
export function releaseBaseline(
	manifestVersion: string,
	tags: readonly string[],
): string {
	const released = tags
		.map((tag) => tag.replace(/^v/, ""))
		.filter((version) => VERSION_SHAPE.test(version));

	return [manifestVersion, ...released].reduce((highest, version) =>
		order(version, highest) > 0 ? version : highest,
	);
}

export function requireIncrement({
	current,
	next,
}: {
	readonly current: string;
	readonly next: string;
}): void {
	if (order(next, current) <= 0) {
		throw new ReleaseError(
			`${next} is not greater than the current version ${current}`,
		);
	}
}

function bumpJsonVersion(
	contents: string,
	{ version }: { readonly version: string },
): string {
	const trailingNewline = contents.endsWith("\n");
	const indent = contents.includes("\t") ? "\t" : 2;
	const parsed = JSON.parse(contents);
	parsed.version = version;
	const bumped = JSON.stringify(parsed, null, indent);

	return trailingNewline ? `${bumped}\n` : bumped;
}

export function bumpTauriConf(
	contents: string,
	{ version }: { readonly version: string },
): string {
	return bumpJsonVersion(contents, { version });
}

export function bumpPackageJson(
	contents: string,
	{ version }: { readonly version: string },
): string {
	return bumpJsonVersion(contents, { version });
}

const CARGO_VERSION_LINE = /^version = "[^"]*"$/m;

export function bumpCargoToml(
	contents: string,
	{ version }: { readonly version: string },
): string {
	if (!CARGO_VERSION_LINE.test(contents)) {
		throw new ReleaseError("no [package] version line found in Cargo.toml");
	}

	// A replacer function, not a template string: String.replace treats "$&",
	// "$1", etc. in a string replacement as its own substitution syntax, which
	// would corrupt output for a version containing a literal "$".
	return contents.replace(CARGO_VERSION_LINE, () => `version = "${version}"`);
}

// Cargo silently rewrites this entry back to Cargo.toml's on-disk version the
// next time any cargo command resolves the lockfile, so it has to move in the
// same commit as Cargo.toml or the sync doesn't survive `just check`.
const TRUNK_LOCK_ENTRY = /(\[\[package\]\]\nname = "trunk"\nversion = )"[^"]*"/;

export function bumpCargoLock(
	contents: string,
	{ version }: { readonly version: string },
): string {
	if (!TRUNK_LOCK_ENTRY.test(contents)) {
		throw new ReleaseError(
			'no [[package]] entry named "trunk" found in Cargo.lock',
		);
	}

	// A replacer function, as in bumpCargoToml above, so a "$" in version is never
	// read as replacement syntax.
	return contents.replace(
		TRUNK_LOCK_ENTRY,
		(_match, prefix: string) => `${prefix}"${version}"`,
	);
}

export function nextVersion({
	baseline,
	level,
}: {
	readonly baseline: string;
	readonly level: string;
}): string {
	const { major, minor, patch } = versionOf(baseline);

	switch (level) {
		case "major":
			return `${major + 1}.0.0`;
		case "minor":
			return `${major}.${minor + 1}.0`;
		case "patch":
			return `${major}.${minor}.${patch + 1}`;
		default:
			throw new ReleaseError(
				`"${level}" is not a bump level; expected major, minor or patch`,
			);
	}
}
