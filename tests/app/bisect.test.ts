import { screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { ONE_COMMIT } from "./drivers/one-commit.js";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const BANNER = "Bisecting in your terminal";

describe("a bisect started in a terminal", () => {
	afterEach(teardown);

	it("is shown over the working tree until it is reset", async () => {
		const app = await setup({ repo: ONE_COMMIT });
		await app.repo.open();
		git(app.repo.path, ["bisect", "start"]);
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await waitFor("the banner", () => screen.queryByText(BANNER));

		git(app.repo.path, ["bisect", "reset"]);
		await app.events.externalChange(app.repo.path);
		app.elapse();
		await waitFor("the banner to clear", () => !screen.queryByText(BANNER));

		expect(screen.queryByText(BANNER)).toBeNull();
	});
});
