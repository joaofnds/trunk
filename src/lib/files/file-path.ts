/** The byte between two folders of a path as Git holds it. */
export const SLASH = 0x2f;

/** Keep Git's trailing slash on an untracked directory entry. */
export function splitFilePath(path: string) {
	const end = path.endsWith("/") ? path.length - 1 : path.length;
	const slash = path.lastIndexOf("/", end - 1);

	return {
		directory: path.slice(0, Math.max(0, slash)),
		name: path.slice(slash + 1),
	};
}

const gitNameDecoder = new TextDecoder("utf-8", {
	fatal: true,
	ignoreBOM: true,
});

export function decodeGitName(bytes: readonly number[]): string | undefined {
	try {
		return gitNameDecoder.decode(Uint8Array.from(bytes));
	} catch {
		return undefined;
	}
}

/** The Rust boundary escapes the whole path if any byte is invalid, so each
 *  valid component shows as the user knows it and only the rest keeps its
 *  escapes. */
export function filePathText(path: string, bytes?: readonly number[]): string {
	if (!bytes) return path;

	const labels: string[] = [];
	let start = 0;
	for (const escaped of path.split("/")) {
		const slash = bytes.indexOf(SLASH, start);
		const end = slash < 0 ? bytes.length : slash;
		labels.push(decodeGitName(bytes.slice(start, end)) ?? escaped);
		start = end + 1;
	}

	return labels.join("/");
}
