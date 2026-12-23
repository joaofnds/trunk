import { type RenderResult, render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import MergeEditor from "../../components/merge/MergeEditor.svelte";
import type { MergeSides } from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import { makeMergeSides } from "./factories.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

type Props = ComponentProps<typeof MergeEditor>;

/** The machine a merge editor runs on, the conflicted files it reads there, and
 *  the editor open on one of them. */
export class MergeEditorHost extends RepositoryReadHost {
	readonly scheduler = new FakeScheduler();
	/** What the user took and typed, which outlives the editor. */
	readonly picks = new MergePicksStore();
	/** How many times the editor asked to close. */
	closed = 0;
	#view: RenderResult<typeof MergeEditor> | null = null;

	static override untilTestEnds(): MergeEditorHost {
		const host = new MergeEditorHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.accepts("save_merge_result");
		host.holds(makeMergeSides());

		return host;
	}

	/** Has every conflicted file read as `sides`. */
	holds(sides: MergeSides): void {
		this.seedResponse("get_merge_sides", sides);
	}

	/** Has each file read as its own sides, and any other file fail the test. */
	holdsFiles(files: Record<string, MergeSides>): void {
		this.answers("get_merge_sides", ({ filePath }) => {
			const sides = files[String(filePath)];
			if (!sides) throw new Error(`No sides are seeded for ${filePath}`);

			return sides;
		});
	}

	async open(props: Partial<Props> = {}): Promise<HTMLElement> {
		const view = render(MergeEditor, {
			props: {
				repoPath: "/repo",
				filePath: "src/main.ts",
				diffPreferences: DiffPreferences.defaults(),
				keysActive: true,
				unlistedDraft: false,
				picks: this.picks,
				onclose: () => this.closed++,
				onresolved: () => {},
				...props,
			},
			context: new Map([[SCHEDULER, this.scheduler]]),
		});
		this.#view = view;
		await repliesShown();

		return view.container;
	}

	/** Shows `filePath` in the open editor. */
	async showFile(filePath: string): Promise<void> {
		await this.update({ filePath });
	}

	async update(props: Partial<Props>): Promise<void> {
		if (!this.#view) throw new Error("expected the editor to be open");

		await this.#view.rerender(props);
		await repliesShown();
	}

	/** Takes the editor off the page, as closing the file does. */
	leave(): void {
		this.#view?.unmount();
	}

	/** The text each save sent, oldest first. */
	get saved(): readonly unknown[] {
		return this.sent("save_merge_result").map(({ content }) => content);
	}
}
