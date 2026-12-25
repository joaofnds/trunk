import type { AppPage } from "./app-page.js";

/** The pages of a suite, each borrowed by one capture at a time. */
export class PagePool {
	private readonly idle: Promise<AppPage>[];

	private constructor(
		pages: readonly AppPage[],
		private readonly openPage: () => Promise<AppPage>,
	) {
		this.idle = pages.map((page) => Promise.resolve(page));
	}

	static async open(
		count: number,
		openPage: () => Promise<AppPage>,
	): Promise<PagePool> {
		const pages = await Promise.all(
			Array.from({ length: count }, () => openPage()),
		);

		return new PagePool(pages, openPage);
	}

	/** Every page nobody has borrowed. */
	idlePages(): Promise<AppPage[]> {
		return Promise.all(this.idle);
	}

	/** A test that waited for a page would spend its own timeout waiting. */
	borrow(): Promise<AppPage> {
		const page = this.idle.pop();
		if (!page) {
			throw new Error(
				"every page is taken: a concurrent suite needs CAPTURES_AT_ONCE pages",
			);
		}

		return page;
	}

	giveBack(page: AppPage): void {
		this.idle.push(Promise.resolve(page));
	}

	/** Opens a page in place of a borrowed one that is not coming back. */
	replaceBorrowed(): void {
		const opening = this.openPage();
		// Whoever borrows the page next hears why it did not open.
		opening.catch(() => undefined);
		this.idle.push(opening);
	}

	/** Resolves once no page is still opening, so each can be closed. */
	async settled(): Promise<void> {
		await Promise.allSettled(this.idle);
	}
}
