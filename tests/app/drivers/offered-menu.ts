import type { AppDriver } from "./index.js";

export async function offeredMenu(app: AppDriver): Promise<string[]> {
	await app.elapseUntil(
		"a context menu",
		() => app.contextMenu.items().length > 0,
	);

	return app.contextMenu.items().map(({ label }) => label);
}
