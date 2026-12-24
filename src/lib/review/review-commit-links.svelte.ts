import { getContext, setContext } from "svelte";
import type { Attachment } from "svelte/attachments";
import { showCopyShaMenu } from "../clipboard.js";
import type { ResolvedHashes } from "../commit-hash-lookups.js";
import { CommitHashText, mayNameCommit } from "../commit-hash-text.js";
import { whenUnselected } from "../unselected.js";

interface ReviewCommitLinks {
	/** The commits that hashes stand for. An effect that asks runs again when
	 *  the repository may answer otherwise. */
	resolve(hashes: readonly string[]): Promise<ResolvedHashes>;
	navigate(oid: string): void;
}

const contextKey = Symbol("review commit links");

export function provideReviewCommitLinks(links: ReviewCommitLinks) {
	setContext(contextKey, links);
}

export function reviewCommitLinks() {
	return getContext<ReviewCommitLinks | undefined>(contextKey);
}

/** Makes the commit hashes in a rendered comment links to their commits, without
 *  reading the comment's text as markup. `source` is what the element shows, and
 *  `fullHash` the commit it names where it shows a shortened hash. */
export function linkCommitReferences(
	links: ReviewCommitLinks | undefined,
	{
		source,
		fullHash,
	}: { readonly source: string; readonly fullHash?: string | undefined },
): Attachment<HTMLElement> | undefined {
	if (!links || !mayNameCommit(source)) return;

	return (element) => {
		const text = new CommitHashText(element, fullHash);
		const hashes = text.hashes;
		if (hashes.length === 0) return;

		$effect(() => showCommits(element, text, links.resolve(hashes)));
		const stopFollowing = followLinks(element, text, links);

		return () => {
			stopFollowing();
			text.restore();
		};
	};
}

/** Links the hashes once their commits are known. Returns a function that
 *  leaves them as they are. */
function showCommits(
	element: HTMLElement,
	text: CommitHashText,
	resolving: Promise<ResolvedHashes>,
): () => void {
	let stop: (() => void) | undefined;
	let wanted = true;
	resolving.then(
		(resolved) => {
			if (wanted) stop = whenUnselected(element, () => text.show(resolved));
		},
		(error: unknown) =>
			console.error("Finding the commits a comment names failed", error),
	);

	return () => {
		wanted = false;
		stop?.();
	};
}

/** Goes to a link's commit on a click and offers to copy its hash on a right
 *  click. A middle click does nothing, where the webview would open a window. */
function followLinks(
	element: HTMLElement,
	text: CommitHashText,
	links: ReviewCommitLinks,
): () => void {
	const listening = new AbortController();
	const on = (
		type: "click" | "auxclick" | "contextmenu",
		follow: (oid: string, event: MouseEvent) => void,
	) => {
		const handle = (event: MouseEvent) => {
			const link = event.target instanceof Element && event.target.closest("a");
			const oid = link ? text.commitOf(link) : undefined;
			if (!oid) return;

			event.preventDefault();
			follow(oid, event);
		};
		element.addEventListener(type, handle, { signal: listening.signal });
	};

	on("click", (oid) => links.navigate(oid));
	on("auxclick", () => {});
	on("contextmenu", (oid, event) => {
		event.stopPropagation();
		void showCopyShaMenu(event, oid);
	});
	return () => listening.abort();
}
