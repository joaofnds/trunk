import type {
	StagingAction,
	StagingSide,
} from "../../lib/staging/working-tree-file.js";
import { repliesShown } from "./replies-shown.js";

interface Landed {
	readonly path: string;
	readonly side: StagingSide;
	readonly emptiedBy: StagingAction | undefined;
}

export class DiffOwner {
	readonly landed: Landed[] = [];
	#reading: Promise<void> = Promise.resolve();

	readonly onstagingaction = (path: string, side: StagingSide) => ({
		isCurrent: () => true,
		complete: (emptiedBy?: StagingAction) => {
			this.landed.push({ path, side, emptiedBy });
			return this.#reading;
		},
	});

	holdReading(): () => Promise<void> {
		const held = Promise.withResolvers<void>();
		this.#reading = held.promise;

		return async () => {
			held.resolve();
			await repliesShown();
		};
	}
}
