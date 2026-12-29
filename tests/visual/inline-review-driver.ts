import type { Locator, Page, Route } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import { REPLY_BODY } from "../../src/__tests__/helpers/thread-parts.js";
import type { RepositoryReviews } from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import "./page/bindings.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function inlineReview(
	repo: RepoSpec,
	file: string,
	replies: readonly string[],
): Scene<InlineReviewDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		const path = await app.openRepository(repo, signal);
		await page
			.getByTestId("commit-row")
			.filter({ hasText: "// WIP" })
			.click({ signal });
		await openUnstagedFile(page, file, signal);
		await page
			.getByRole("button", { name: "Side-by-side view", exact: true })
			.click({ signal });
		const viewport = page.locator(`[data-pane="split"] ${DIFF_VIEWPORT}`);
		await commentOnHunk(viewport, "Root comment", signal);
		await sendReplies(app, path, replies);
		const latest = replies.at(-1);
		if (latest) {
			await viewport.getByText(latest, { exact: true }).waitFor({ signal });
		}

		return new InlineReviewDriver(page, page.locator(DIFF_VIEWPORT), signal);
	};
}

export function withRange(
	review: Scene<InlineReviewDriver>,
	start: number,
	end: number,
): Scene<InlineReviewDriver> {
	return async (app, signal) => {
		const driver = await review(app, signal);
		await driver.switchToUnified();
		await driver.addRange(start, end, "Check the application paths.");

		return driver;
	};
}

export async function commentOnHunk(
	viewport: Locator,
	text: string,
	signal: AbortSignal,
): Promise<void> {
	const exact = true;
	await viewport
		.getByRole("button", { name: "Comment hunk", exact })
		.click({ signal });
	await viewport
		.getByRole("textbox", { name: "Comment", exact })
		.fill(text, { signal });
	await viewport
		.getByRole("button", { name: "Add Comment", exact })
		.click({ signal });

	const lastLine = text.split("\n").at(-1) ?? text;
	await viewport.getByText(lastLine, { exact }).waitFor({ signal });
}

export async function sendReplies(
	app: AppPage,
	path: string,
	replies: readonly string[],
): Promise<void> {
	const reviews = await app.invoke<RepositoryReviews>("read_reviews", { path });
	const thread = reviews.active?.threads.at(0);
	if (!thread) throw new Error("the submitted inline comment has no thread");

	for (const text of replies) {
		await app.invoke("add_reply", {
			path,
			threadId: thread.id,
			text,
			delivery: "send",
		});
	}
}

/** Each card stops Tab at every control it draws, and each line between two
 *  cards at its line numbers. */
const MAX_STOPS_BETWEEN_CARDS = 40;

class InlineReviewDriver {
	constructor(
		private readonly page: Page,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
	) {}

	private rangeCard(scope?: string): Locator {
		return this.viewport.getByRole("article", {
			name: scope ?? /^Comment on (?:(?:before|after) )?lines /,
			exact: scope !== undefined,
		});
	}

	async addRange(start: number, end: number, text: string): Promise<void> {
		const options = { signal: this.signal };
		const grip = (line: number) =>
			this.viewport.getByRole("button", {
				name: new RegExp(`^Select (?:added )?line ${line}$`),
			});

		await grip(start).press("Enter", options);
		await grip(end).press("Shift+Enter", options);
		await this.viewport
			.getByRole("button", {
				name: `Comment on ${end - start + 1} Lines`,
				exact: true,
			})
			.click(options);
		await this.viewport
			.getByRole("textbox", { name: "Comment", exact: true })
			.fill(text, options);
		await this.viewport
			.getByRole("button", { name: "Add Comment", exact: true })
			.click(options);
		await this.viewport.getByText(text, { exact: true }).waitFor(options);
		// Move off the composer and its replacement card before reading rest paint.
		await this.page.getByTestId("diff-path").hover(options);
		await painted(this.page);
	}

	async hoverRange(scope: string): Promise<void> {
		await this.hover(this.rangeCard(scope));
	}

	async hoverRangeButton(scope: string): Promise<void> {
		const card = this.rangeCard(scope);

		await this.hover(card.getByRole("button", { name: "Collapse thread" }));
	}

	private async hover(target: Locator): Promise<void> {
		await target.hover({ signal: this.signal });
		await painted(this.page);
	}

	async tabBetweenRanges(from: string, to: string): Promise<boolean> {
		const options = { signal: this.signal };
		const hovered = this.rangeCard(from);
		await hovered.focus(options);
		const card = this.rangeCard(to);
		for (let step = 0; step < MAX_STOPS_BETWEEN_CARDS; step++) {
			await this.page.keyboard.press("Tab");
			const focused = await card.evaluate(
				(element) =>
					element !== document.activeElement &&
					element.contains(document.activeElement),
				undefined,
				options,
			);
			if (focused) {
				await painted(this.page);
				return hovered.evaluate(
					(element) => element.matches(":hover"),
					undefined,
					options,
				);
			}
		}

		return false;
	}

	async cancelRangeEdit(scope: string): Promise<void> {
		const options = { signal: this.signal };
		const card = this.rangeCard(scope);
		await card.getByRole("button", { name: "Edit comment" }).click(options);

		const editor = card.getByRole("textbox", { name: "Edit comment" });

		await this.page.getByTestId("diff-path").hover(options);
		await editor.press("Escape", options);
		await editor.waitFor({ ...options, state: "hidden" });
		await painted(this.page);
	}

	paintedRanges() {
		return this.viewport.evaluate(
			(viewport) => window.__trunkReviewCards.read(viewport),
			undefined,
			{ signal: this.signal },
		);
	}

	rangeEdgeMeetsCard(lines: number, scope: string): Promise<boolean> {
		return this.rangeCard(scope).evaluate(
			(card, lines) => window.__trunkReviewCards.edgeMeets(card, lines),
			lines,
			{ signal: this.signal },
		);
	}

	async foldRange(scope?: string): Promise<void> {
		await this.rangeCard(scope)
			.getByRole("button", { name: "Collapse thread" })
			.click({ signal: this.signal });
		await painted(this.page);
	}

	async rangePresentation(
		scope: string,
	): Promise<{ staticScope: boolean; returnControl: boolean }> {
		const label = this.rangeCard(scope).getByText(scope, { exact: true });
		const visible = await label.isVisible();
		const staticScope = visible
			? await label.evaluate(
					(element) => {
						const control = element.closest(
							"button, a, [role=button], [tabindex]:not([tabindex='-1'])",
						);
						const card = element.closest("article, [role=article]");

						return control === null || card === null || !card.contains(control);
					},
					undefined,
					{ signal: this.signal },
				)
			: false;
		const returnControl = await this.page
			.getByRole("button", {
				name: "Back to comment",
				exact: true,
			})
			.isVisible();

		return { staticScope, returnControl };
	}

	/** The edits and deletes the thread shows while the pointer is elsewhere. */
	async restingEdits(): Promise<string[]> {
		await this.page.getByTestId("diff-path").hover({ signal: this.signal });
		await painted(this.page);

		return this.viewport
			.getByRole("button", { name: /^(Edit|Delete) (comment|reply)$/ })
			.evaluateAll((buttons) =>
				buttons
					.filter((button) => button.checkVisibility({ opacityProperty: true }))
					.map((button) => button.getAttribute("aria-label") ?? ""),
			);
	}

	private get showEarlier(): Locator {
		return this.viewport.getByRole("button", {
			name: /^Show \d+ (?:more|earlier) replies$/,
		});
	}

	async expandEarlierReplies(firstReplyLine: string): Promise<void> {
		await this.showEarlier.click({ signal: this.signal });
		await this.viewport
			.getByText(firstReplyLine, { exact: true })
			.waitFor({ signal: this.signal });
		await painted(this.page);
	}

	async collapseEarlierRepliesFromKeyboard(): Promise<void> {
		await this.page.keyboard.press("Enter");
		await this.showEarlier.waitFor({ signal: this.signal });
	}

	earlierRepliesToggleHasFocus(): Promise<boolean> {
		return this.showEarlier.evaluate(
			(button) => button === document.activeElement,
		);
	}

	async readFromParagraph(text: string, offset: number): Promise<void> {
		await this.viewport.getByText(text, { exact: true }).evaluate(
			(paragraph, y) => {
				const viewport = paragraph.closest<HTMLElement>(
					'[data-testid="diff-viewport"]',
				);
				if (!viewport) {
					throw new Error("the paragraph is outside the diff viewport");
				}

				const from = viewport.scrollTop;
				const handled = new Promise<void>((resolve) =>
					viewport.addEventListener("scroll", () => resolve(), { once: true }),
				);

				viewport.scrollTop +=
					paragraph.getBoundingClientRect().top -
					viewport.getBoundingClientRect().top -
					y;
				if (viewport.scrollTop === from) return;

				return handled;
			},
			offset,
			{ signal: this.signal },
		);
		await painted(this.page);
	}

	async delayIllustration(url: string): Promise<() => Promise<void>> {
		const request = Promise.withResolvers<Route>();
		await this.page.route(url, (route) => request.resolve(route));

		return async () => {
			const route = await request.promise;
			await route.fulfill({
				contentType: "image/svg+xml",
				body: '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="160"/>',
			});

			await this.page.waitForFunction(
				(src) =>
					Array.from(document.images).some(
						(image) => image.src === src && image.naturalHeight > 0,
					),
				url,
				{ signal: this.signal },
			);
			await painted(this.page);
			await this.page.unroute(url);
		};
	}

	async scrollAsImageLoads(by: number): Promise<void> {
		await this.viewport.evaluate(
			(viewport, by) =>
				viewport.addEventListener(
					"load",
					() => {
						viewport.scrollTop += by;
					},
					{ capture: true, once: true },
				),
			by,
			{ signal: this.signal },
		);
	}

	/** Resolves once the viewport holding `text` scrolls further than `limit`,
	 *  which it does when the rows above it have grown and been measured. The
	 *  measure reaches the viewport through the row's resize observer, so the
	 *  frame it lands in is the browser's to choose. */
	async scrollLimitGrows(text: string, limit: number): Promise<void> {
		const paragraph = await this.viewport
			.getByText(text, { exact: true })
			.elementHandle({ timeout: 0 });
		await this.page.waitForFunction(
			({ paragraph, limit }) => {
				const viewport = paragraph?.closest('[data-testid="diff-viewport"]');
				if (!viewport) {
					throw new Error("the paragraph is outside the diff viewport");
				}

				return viewport.scrollHeight - viewport.clientHeight > limit;
			},
			{ paragraph, limit },
			{ signal: this.signal },
		);
	}

	paragraphPosition(text: string) {
		return this.viewport
			.getByText(text, { exact: true })
			.evaluate((paragraph) => {
				const viewport = paragraph.closest('[data-testid="diff-viewport"]');
				if (!viewport) {
					throw new Error("the paragraph is outside the diff viewport");
				}

				return {
					offset:
						paragraph.getBoundingClientRect().top -
						viewport.getBoundingClientRect().top,
					scrollTop: viewport.scrollTop,
					scrollLimit: viewport.scrollHeight - viewport.clientHeight,
				};
			});
	}

	async switchToUnified(): Promise<void> {
		const options = { signal: this.signal };
		await this.page
			.getByRole("button", { name: "Inline view", exact: true })
			.click(options);
		await this.page
			.locator(`[data-pane="hunk"] ${DIFF_VIEWPORT}`)
			.waitFor(options);
		await painted(this.page);
	}

	async showFullFile(): Promise<void> {
		const options = { signal: this.signal };
		await this.page
			.getByRole("button", { name: "Show full file", exact: true })
			.click(options);
		await this.page
			.locator(`[data-pane="full"] ${DIFF_VIEWPORT}`)
			.waitFor(options);
		await painted(this.page);
	}

	async scrollToEnd(): Promise<void> {
		await this.viewport.evaluate(
			(element) => {
				const from = element.scrollTop;
				const handled = new Promise<void>((resolve) =>
					element.addEventListener("scroll", () => resolve(), { once: true }),
				);

				element.scrollTop = element.scrollHeight;
				if (element.scrollTop === from) return;

				return handled;
			},
			undefined,
			{ signal: this.signal },
		);
		await painted(this.page);
	}

	async backToRecentReplies(): Promise<void> {
		await this.viewport
			.getByRole("button", { name: "Back to recent replies", exact: true })
			.click({ signal: this.signal });
		await this.showEarlier.waitFor({ signal: this.signal });
		await painted(this.page);
	}

	async replyTexts(): Promise<string[]> {
		const texts = await this.viewport.locator(REPLY_BODY).allTextContents();
		return texts.map((text) => text.trim());
	}

	focusedReply(): Promise<string | null> {
		return this.viewport
			.locator(`[data-thread-entry]:focus ${REPLY_BODY}`)
			.evaluateAll((elements) => elements[0]?.textContent?.trim() ?? null);
	}

	tail(latest: string) {
		return this.viewport.evaluate(
			(viewport, latest) => window.__trunkReviewCards.tail(viewport, latest),
			latest,
			{ signal: this.signal },
		);
	}
}
