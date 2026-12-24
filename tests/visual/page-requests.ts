import type { Page, Request } from "playwright";

/** The files a page has asked its server for and not received yet. */
export class PageRequests {
	private readonly unanswered = new Set<Request>();

	constructor(page: Page) {
		page.on("request", (request) => this.unanswered.add(request));
		page.on("requestfinished", (request) => this.unanswered.delete(request));
		page.on("requestfailed", (request) => this.unanswered.delete(request));
	}

	describe(): string {
		if (this.unanswered.size === 0) return "no page request outstanding";

		const lines = Array.from(this.unanswered).map(
			(request) => `  ${request.method()} ${request.url()}`,
		);
		return `${lines.length} page request(s) outstanding:\n${lines.join("\n")}`;
	}
}
