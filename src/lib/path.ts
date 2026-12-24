import { homeDir } from "@tauri-apps/api/path";

let homeFolder: string | undefined;

async function getHome(): Promise<string> {
	if (homeFolder === undefined) {
		homeFolder = await homeDir().catch(() => "");
	}
	return homeFolder;
}

// Repository paths come from the native folder picker or the backend as absolute
// paths. A backslash inside an absolute Unix path is part of a filename.
type PathSeparator = "/" | "\\";

export function repositorySeparator(path: string): PathSeparator {
	return /^(?:[a-z]:[/\\]|\\\\)/i.test(path) ? "\\" : "/";
}

function forwardSlashes(path: string, separator: PathSeparator): string {
	return separator === "\\" ? path.replaceAll("\\", "/") : path;
}

/** A repository on another machine: `tailnet://<machine><absolute path>`. */
const ON_ANOTHER_MACHINE = /^tailnet:\/\/([^/]+)(\/.*)$/;

/** The machine a repository is on when that is not the one the window runs on. */
export function machineOf(path: string): string | null {
	return ON_ANOTHER_MACHINE.exec(path)?.[1] ?? null;
}

/** The path a repository has on the machine it lives on. */
function onItsMachine(path: string): string {
	return ON_ANOTHER_MACHINE.exec(path)?.[2] ?? path;
}

/** The folders of a repository's path, on the machine it lives on. */
export function repositoryParts(path: string): string[] {
	const there = onItsMachine(path);

	return forwardSlashes(there, repositorySeparator(there))
		.replace(/\/+$/, "")
		.split("/");
}

/** The folder a repository sits in, on the machine it lives on, written as
 *  `displayed` writes the repository's path. */
export function repositoryParent({
	path,
	displayed,
}: {
	readonly path: string;
	readonly displayed: string;
}): string {
	return parentFolder({
		path: onItsMachine(path),
		displayed: onItsMachine(displayed),
	});
}

function parentFolder({
	path,
	displayed,
}: {
	readonly path: string;
	readonly displayed: string;
}): string {
	const separator = repositorySeparator(path);
	const normalized = forwardSlashes(displayed, separator).replace(/\/+$/, "");
	const last = normalized.lastIndexOf("/");
	if (last === -1) return "";
	if (
		last === 0 ||
		(separator === "\\" && /^[a-z]:\//i.test(normalized) && last === 2)
	) {
		return displayed.slice(0, last + 1);
	}
	return displayed.slice(0, last);
}

/** The path as the user reads it: under their home folder it starts at `~`. */
export async function pathFromHome(path: string): Promise<string> {
	return writtenFrom({ home: await getHome(), path });
}

export function writtenFrom({
	home,
	path,
}: {
	readonly home: string;
	readonly path: string;
}): string {
	if (!home) return path;

	const separator = repositorySeparator(path);
	const normalized = forwardSlashes(path, separator);
	const homePath = forwardSlashes(home, separator).replace(/\/+$/, "");
	if (normalized === homePath) return `~${separator}`;

	const prefix = `${homePath}/`;
	return normalized.startsWith(prefix)
		? `~${separator}${path.slice(prefix.length)}`
		: path;
}

/** The name a repository goes by in a tab, a list or a message: its folder's
 *  name, followed by its machine's when that is not the one the window runs on. */
export function repositoryName(path: string): string {
	const elsewhere = ON_ANOTHER_MACHINE.exec(path);
	if (!elsewhere) return folderName(path);

	const [, machine, pathThere] = elsewhere;
	return `${folderName(pathThere)} on ${machine}`;
}

/** The name of a repository's folder, on the machine it lives on. */
export function folderName(path: string): string {
	return repositoryParts(path).at(-1) || path;
}
