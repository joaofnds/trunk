import { fireEvent, screen } from "@testing-library/svelte";
import type { AppDriver } from "./index.js";
import { openTabMenu } from "./tab-strip.js";

/** One way the user moves a tab along the strip. */
export type MoveTab = (app: AppDriver, name: string) => Promise<unknown>;

export function choosing(item: "Move Left" | "Move Right"): MoveTab {
	return async (app, name) => {
		await openTabMenu(app, name);
		app.contextMenu.choose(item);
	};
}

export function pressing(key: "ArrowLeft" | "ArrowRight"): MoveTab {
	return (_app, name) =>
		fireEvent.keyDown(screen.getByRole("tab", { name }), {
			key,
			metaKey: true,
			shiftKey: true,
		});
}
