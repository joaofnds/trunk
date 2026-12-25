import { fireEvent, type RenderResult, render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import MergeEditor from "../../components/merge/MergeEditor.svelte";
import type { MergeSides } from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { MERGE_LINE_HEIGHT } from "../../lib/merge/merge-line-height.js";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { clockContext } from "./clock-context.js";
import { makeMergeSides } from "./factories.js";
import { type Side, scrollerOf } from "./merge-editor.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

type Props = ComponentProps<typeof MergeEditor>;

export class MergeEditorHost extends RepositoryReadHost {
	readonly scheduler = new FakeScheduler();
	readonly picks = new MergePicksStore();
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

	holds(sides: MergeSides): void {
		this.seedResponse("get_merge_sides", sides);
	}

	holdsFiles(files: Record<string, MergeSides>): void {
		this.answers("get_merge_sides", ({ filePath }) => {
			const sides = files[filePath];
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
			context: clockContext(this.scheduler),
		});
		this.#view = view;
		await repliesShown();

		return view.container;
	}

	async showFile(filePath: string): Promise<void> {
		await this.update({ filePath });
	}

	async update(props: Partial<Props>): Promise<void> {
		if (!this.#view) throw new Error("expected the editor to be open");

		await this.#view.rerender(props);
		await repliesShown();
	}

	async scrollTo(side: Side, line: number): Promise<void> {
		const scroller = scrollerOf(side);
		scroller.scrollTop = line * MERGE_LINE_HEIGHT;
		await fireEvent.scroll(scroller);
		this.scheduler.drawFrame();
		await repliesShown();
	}

	leave(): void {
		this.#view?.unmount();
	}

	get saved(): readonly unknown[] {
		return this.sent("save_merge_result").map(({ content }) => content);
	}
}
