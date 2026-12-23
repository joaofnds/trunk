import type { AppPage } from "./app-page.js";

/** Opens what a test looks at on `app` and answers the driver for it, until
 *  `signal` says vitest abandoned the test. */
export type Scene<Driver> = (
	app: AppPage,
	signal: AbortSignal,
) => Promise<Driver>;
