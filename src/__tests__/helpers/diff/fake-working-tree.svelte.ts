import type { DiffWorkingTree } from "../../../lib/diff/diff-working-tree.js";
import { displayPath, type FileKey } from "../../../lib/files/file-status.js";
import type {
	StagingAction,
	StagingSide,
} from "../../../lib/staging/working-tree-file.js";
import { repliesShown } from "../replies-shown.js";

interface Landed {
	readonly path: string;
	readonly side: StagingSide;
	readonly emptiedBy: StagingAction | undefined;
}

export const HEAD = "1111111111111111111111111111111111111111";
const NEXT_HEAD = "2222222222222222222222222222222222222222";

export class FakeWorkingTree implements DiffWorkingTree {
	readonly landed: Landed[] = [];
	#reading: Promise<void> = Promise.resolve();
	#showsAnotherFile = false;
	#changes = $state(0);
	#writes = $state(0);
	#headCommit = $state(HEAD);

	get diskChangeCount(): number {
		return this.#changes;
	}

	get repositoryWriteCount(): number {
		return this.#writes;
	}

	get headCommit(): string {
		return this.#headCommit;
	}

	readonly beginAction = (path: FileKey, side: StagingSide) => ({
		isCurrent: () => !this.#showsAnotherFile,
		complete: (emptiedBy?: StagingAction) => {
			this.landed.push({ path: displayPath(path), side, emptiedBy });
			return this.#reading;
		},
	});

	change(): void {
		this.#changes += 1;
		this.writeElsewhere();
	}

	writeElsewhere(): void {
		this.#writes += 1;
	}

	commit(): void {
		this.#headCommit = NEXT_HEAD;
	}

	showAnotherFile(): void {
		this.#showsAnotherFile = true;
	}

	holdReading(): () => Promise<void> {
		const held = Promise.withResolvers<void>();
		this.#reading = held.promise;

		return async () => {
			held.resolve();
			await repliesShown();
		};
	}
}
