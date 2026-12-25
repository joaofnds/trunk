import type { AppPage } from "./app-page.js";

export type Scene<Driver> = (
	app: AppPage,
	signal: AbortSignal,
) => Promise<Driver>;
