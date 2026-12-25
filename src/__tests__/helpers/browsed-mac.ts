import type { EntryThere, FolderThere } from "../../lib/command-replies.js";
import { listMacs, macsListed, sharing } from "./listed-macs.js";
import type { RepositoryReadHost } from "./repository-read-host.js";
import {
	keyIn,
	pick,
	ShownPicker,
	searchFor,
	searchNamed,
	twoRecent,
} from "./shown-repository-picker.js";

const FIELD = "Search folders on m5p";

function folder(
	path: string,
	entries: readonly EntryThere[],
	repository = false,
): FolderThere {
	return {
		kind: "listed",
		name: `tailnet://m5p${path}`,
		path,
		repository,
		entries,
		dropped: 0,
	};
}

function subfolder(path: string, is: Partial<EntryThere> = {}): EntryThere {
	return {
		name: `tailnet://m5p${path}`,
		path,
		repository: false,
		hidden: false,
		modified: 0,
		...is,
	};
}

/** Ada's home folder on m5p, with a hidden folder and one of code. */
export const home = folder("/Users/ada", [
	subfolder("/Users/ada/.t3", { hidden: true }),
	subfolder("/Users/ada/code"),
]);

/** What m5p answers for each folder, by the path it is asked with. */
export const folders: Readonly<Record<string, FolderThere>> = {
	"~": home,
	"~/.t3": folder("/Users/ada/.t3", [
		subfolder("/Users/ada/.t3/wt", { repository: true }),
	]),
	"~/code": folder("/Users/ada/code", []),
	"~/code/trunk": folder("/Users/ada/code/trunk", [], true),
	"/Users": folder("/Users", [subfolder("/Users/ada")]),
	"/gone": { kind: "failed", why: "/gone does not exist" },
};

/** The one Mac the user has beside this one, m5p, whose folders the picker
 *  browses. */
export class BrowsedMac {
	constructor(private readonly host: RepositoryReadHost) {
		host.preferences.set("recent_repos", twoRecent);
		listMacs(host, macsListed("m5p"), { m5p: sharing() });
		this.answerFolders(folders);
	}

	/** Answers each folder with what `answers` holds under its path, a promise
	 *  included. */
	answerFolders(
		answers: Readonly<Record<string, FolderThere | Promise<FolderThere>>>,
	): void {
		this.host.answers(
			"machine_folder",
			({ folder }) => answers[String(folder)],
		);
	}

	/** Every folder asked for, in order. */
	get asked(): unknown[] {
		return this.host.sent("machine_folder").map(({ folder }) => folder);
	}

	get field(): HTMLInputElement {
		return searchNamed(FIELD);
	}

	/** Opens the picker and browses m5p from home. */
	async browse(): Promise<ShownPicker> {
		const picker = await ShownPicker.show();
		await pick(/m5p.*Sharing/);
		await pick("Browse folders on m5p…");

		return picker;
	}

	write(path: string): Promise<void> {
		return searchFor(FIELD, path);
	}

	key(key: string, modifiers?: KeyboardEventInit): Promise<void> {
		return keyIn(FIELD, key, modifiers);
	}
}
