import type { AppPage } from "./app-page.js";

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

	replaceBorrowed(): void {
		const opening = this.openPage();
		// Whoever borrows the page next hears why it did not open.
		opening.catch(() => undefined);
		this.idle.push(opening);
	}

	async settled(): Promise<void> {
		await Promise.allSettled(this.idle);
	}
}
