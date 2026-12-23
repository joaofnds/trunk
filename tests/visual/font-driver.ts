import type { Locator, Page } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

/** The names the driver gives the app's three fonts, so an element's computed
 *  family says which of them it follows. No machine has them installed. */
export const INTERFACE = "InterfaceFace";
export const TEXT = "TextFace";
export const CODE = "CodeFace";

const TOKENS = {
	"--font-sans": INTERFACE,
	"--font-prose": TEXT,
	"--font-mono": CODE,
};

/** The window of `repo` with each of the app's fonts named apart from the
 *  others. */
export function fonts(repo: RepoSpec): Scene<FontDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await app.page.evaluate((tokens) => {
			for (const [token, family] of Object.entries(tokens))
				document.documentElement.style.setProperty(token, family);
		}, TOKENS);

		return new FontDriver(app.page, signal);
	};
}

/** Opens each surface that holds text a person wrote and reads the font every
 *  part of it follows. */
export class FontDriver {
	constructor(
		private readonly page: Page,
		private readonly signal: AbortSignal,
	) {}

	async commit(subject: string) {
		await this.page
			.getByTestId("commit-row")
			.filter({ hasText: subject })
			.click({ signal: this.signal });
		const message = this.page.getByRole("region", {
			name: "Commit message",
			exact: true,
		});

		return this.families({
			summary: message.getByText(subject, { exact: true }),
			body: message.getByTestId("commit-body").locator("[data-prose-block]"),
		});
	}

	async commitForm() {
		return this.families({
			summary: this.page.getByPlaceholder("Summary (required)"),
			description: this.page.getByPlaceholder("Description (optional)"),
			submit: this.page.getByTestId("commit-form-submit"),
		});
	}

	/** Comments on the first hunk of `file` and replies, then starts another
	 *  reply and previews it. */
	async review(file: string, comment: string, reply: string) {
		const options = { signal: this.signal };
		await openUnstagedFile(this.page, file, this.signal);
		await this.button("Comment Hunk").click(options);
		await this.field("Comment").fill(comment, options);
		await this.button("Add comment").click(options);
		await this.field("Reply").fill(reply, options);
		const card = this.page.getByRole("article").filter({ hasText: comment });
		await card.getByTestId("comment-submit").click(options);
		await card.getByText(reply, { exact: true }).waitFor(options);
		const written = await this.families({
			comment: card.getByText(comment, { exact: true }),
			reply: card.getByText(reply, { exact: true }),
			field: this.field("Reply"),
		});

		await this.field("Reply").fill("draft", options);
		const action = await this.families({ action: this.button("Preview") });
		await this.button("Preview").click(options);
		const preview = this.page.getByRole("region", { name: "Comment preview" });
		return {
			...written,
			...action,
			...(await this.families({ preview: preview.getByText("draft") })),
		};
	}

	async renderedMarkdown(file: string, paragraph: string, code: string) {
		await openUnstagedFile(this.page, file, this.signal);
		await this.page
			.getByTitle("Show rendered markdown", { exact: true })
			.click({ signal: this.signal });
		const rendered = this.page.locator(".rendered-diff");

		return this.families({
			paragraph: rendered.getByText(paragraph, { exact: true }),
			code: rendered.getByText(code, { exact: true }),
		});
	}

	private button(name: string): Locator {
		return this.page.getByRole("button", { name, exact: true });
	}

	private field(name: string): Locator {
		return this.page.getByRole("textbox", { name, exact: true });
	}

	private async families<Part extends string>(
		parts: Record<Part, Locator>,
	): Promise<Record<Part, string>> {
		const read = Object.entries<Locator>(parts).map(async ([part, locator]) => [
			part,
			await locator
				.first()
				.evaluate(
					(element) => getComputedStyle(element).fontFamily,
					undefined,
					{ signal: this.signal },
				),
		]);

		return Object.fromEntries(await Promise.all(read));
	}
}
