import type {
	StagingAction,
	StagingSide,
} from "../../lib/staging/working-tree-file.js";
import { repliesShown } from "./replies-shown.js";

interface Landed {
	readonly path: string;
	readonly side: StagingSide;
	/** What left the file with no change, or undefined where it still has one. */
	readonly emptiedBy: StagingAction | undefined;
}

/** The owner of a diff, which reads it again after each staging action. */
export class DiffOwner {
	/** Every action that landed, with the file and side it was pressed on. */
	readonly landed: Landed[] = [];
	#reading: Promise<void> = Promise.resolve();

	readonly onstagingaction = (path: string, side: StagingSide) => ({
		isCurrent: () => true,
		complete: (emptiedBy?: StagingAction) => {
			this.landed.push({ path, side, emptiedBy });
			return this.#reading;
		},
	});

	/** Keeps the diff from being read again until the answer is called. */
	holdReading(): () => Promise<void> {
		const held = Promise.withResolvers<void>();
		this.#reading = held.promise;

		return async () => {
			held.resolve();
			await repliesShown();
		};
	}
}
