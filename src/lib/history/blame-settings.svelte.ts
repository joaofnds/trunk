import type { BlameSettingsVersion } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

interface BlameSettingsView {
	repoPath(): string;
	/** False while nothing shows who changed a line. */
	wanted(): boolean;
	/** Reads what moves with every write to the repository. */
	readWrites(): void;
}

interface SettingsRead {
	readonly repo: string;
	/** Null where git could not read them. */
	readonly version: BlameSettingsVersion | null;
}

/** The ignore lists, the mailmap and the configuration Git blames by, which can
 *  move under a diff that stays the same. Construct during component
 *  initialisation. */
export class BlameSettings {
	#last: SettingsRead | null = null;
	#moves = $state(0);

	constructor(view: BlameSettingsView) {
		$effect(() => {
			view.readWrites();
			const repo = view.repoPath();
			if (!view.wanted()) return;

			let current = true;
			void versionOf(repo).then((version) => {
				if (current) this.#keep({ repo, version });
			});

			return () => {
				current = false;
			};
		});
	}

	/** Counts the times they moved since the first read. */
	get moves(): number {
		return this.#moves;
	}

	#keep(read: SettingsRead): void {
		const last = this.#last;
		this.#last = read;
		if (last?.repo === read.repo && last.version !== read.version) {
			this.#moves += 1;
		}
	}
}

/** Settings git cannot read refuse the blame as well, and the blame says why. */
function versionOf(repo: string): Promise<BlameSettingsVersion | null> {
	return safeInvoke("blame_settings", { path: repo }).catch(() => null);
}
