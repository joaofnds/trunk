import type {
	ContentMode,
	LayoutMode,
	RenderMode,
} from "../files/diff-modes.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";
import type { ShownDiff } from "./shown-diff.svelte.js";
import type { SourceJump } from "./source-jump.svelte.js";

export interface DiffModes {
	readonly content: ContentMode;
	readonly layout: LayoutMode;
	readonly render: RenderMode;
	chooseContent(mode: ContentMode): void;
	chooseLayout(mode: LayoutMode): void;
	chooseRender(mode: RenderMode): void;
}

interface ViewModesView {
	readonly shown: Pick<ShownDiff, "byteEscaped" | "kind">;
	readonly jump: Pick<SourceJump, "end" | "showsSource">;
	preferences(): Pick<DiffPreferences, "layoutMode" | "renderMode">;
	contentMode(): ContentMode;
	changeContentMode(mode: ContentMode): void;
	clearSelection(): void;
}

/** A file opened whole, a jump to a line and a name that is not UTF-8 text each
 *  override what the reader chose, which stays saved for the next diff. */
export class ViewModes implements DiffModes {
	readonly content: ContentMode = $derived.by(() =>
		this.view.shown.kind === "current_file" ? "full" : this.view.contentMode(),
	);
	readonly layout: LayoutMode = $derived.by(
		() => this.view.preferences().layoutMode.value,
	);
	readonly render: RenderMode = $derived.by(() =>
		this.view.jump.showsSource || this.view.shown.byteEscaped
			? "source"
			: this.view.preferences().renderMode.value,
	);

	constructor(private readonly view: ViewModesView) {}

	chooseContent(mode: ContentMode): void {
		this.view.clearSelection();
		this.view.changeContentMode(mode);
	}

	chooseLayout(mode: LayoutMode): void {
		this.view.clearSelection();
		this.view.preferences().layoutMode.choose(mode);
	}

	chooseRender(mode: RenderMode): void {
		this.view.jump.end();
		this.view.preferences().renderMode.choose(mode);
	}
}
