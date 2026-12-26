import { render } from "@testing-library/svelte";
import { ReviewRenaming } from "../../../lib/review/review-renaming.svelte.js";
import { provideUpdatePreparation } from "../../../lib/updates/updates-context.js";
import ComponentScope from "../component-scope.svelte";
import { RecordedPreparation } from "../recorded-preparation.js";

export class RenamedReview {
	readonly update = new RecordedPreparation();
	#renaming: ReviewRenaming | undefined;

	constructor(repoPath: string) {
		render(ComponentScope, {
			init: () => {
				provideUpdatePreparation(this.update.coordinator);
				this.#renaming = new ReviewRenaming(() => repoPath);
			},
		});
	}

	get field(): ReviewRenaming {
		if (!this.#renaming) throw new Error("the title has not been drawn");

		return this.#renaming;
	}
}
