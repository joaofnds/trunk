import type { AppDriver } from "./index.js";

export const offeredMenu = (app: AppDriver) =>
	app.elapseUntil("a context menu", () => {
		const labels = app.contextMenu.items().map(({ label }) => label);
		return labels.length > 0 ? labels : null;
	});
