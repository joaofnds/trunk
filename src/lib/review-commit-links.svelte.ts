import { getContext, setContext } from "svelte";
import type { Attachment } from "svelte/attachments";
import { showCopyShaMenu } from "./clipboard.js";

type ResolvedHashes = Record<string, string | undefined>;
type ResolveHashes = (hashes: string[]) => Promise<ResolvedHashes>;

interface ReviewCommitLinks {
	resolve: ResolveHashes;
	navigate(oid: string): void;
}

const contextKey = Symbol("review commit links");

export function provideReviewCommitLinks(links: ReviewCommitLinks) {
	setContext(contextKey, links);
}

export function reviewCommitLinks() {
	return getContext<ReviewCommitLinks | undefined>(contextKey);
}

const HASH_LOOKUP_BATCH_SIZE = 128;

// The cache belongs to one repo
// view at one revision, so concurrent cards share requests and stale misses expire.
export function batchCommitHashLookups(lookup: ResolveHashes): ResolveHashes {
	const cached = new Map<string, Promise<string | undefined>>();
	let queued: string[] = [];
	let batch: Promise<ResolvedHashes> | undefined;

	async function flush() {
		const hashes = queued;
		queued = [];
		batch = undefined;
		const resolved: ResolvedHashes = {};
		for (let at = 0; at < hashes.length; at += HASH_LOOKUP_BATCH_SIZE) {
			Object.assign(
				resolved,
				await lookup(hashes.slice(at, at + HASH_LOOKUP_BATCH_SIZE)),
			);
		}
		return resolved;
	}

	function resolve(hash: string): Promise<string | undefined> {
		const existing = cached.get(hash);
		if (existing) return existing;

		queued.push(hash);
		batch ??= Promise.resolve().then(flush);
		const requested = batch.then(
			(resolved) => resolved[hash],
			(error: unknown) => {
				cached.delete(hash);
				throw error;
			},
		);
		cached.set(hash, requested);
		return requested;
	}

	return async (hashes) =>
		Object.fromEntries(
			await Promise.all(
				hashes.map(async (hash) => [hash, await resolve(hash)]),
			),
		);
}

const COMMIT_HASH = /(?<!\w)[a-f\d]{4,40}(?!\w)/gi;

interface HashReference {
	label: string;
	index: number;
	hash: string;
}

/** Upgrade text in rendered comments without interpreting their content as links. */
export function linkCommitReferences(
	links: ReviewCommitLinks | undefined,
	source: string,
	fullHash?: string,
): Attachment<HTMLElement> | undefined {
	if (!links || !/[a-f\d]{4}/i.test(source)) return;

	return (node) => {
		const document = node.ownerDocument;
		const texts: { text: Text; matches: HashReference[] }[] = [];
		const hashes = new Set<string>();
		const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
		for (let text = walker.nextNode(); text; text = walker.nextNode()) {
			if (!(text instanceof Text) || text.parentElement?.closest("a")) continue;
			const matches = Array.from(text.data.matchAll(COMMIT_HASH), (match) => ({
				label: match[0],
				index: match.index,
				hash: (fullHash ?? match[0]).toLowerCase(),
			}));
			if (matches.length === 0) continue;
			texts.push({ text, matches });
			for (const { hash } of matches) hashes.add(hash);
		}
		if (hashes.size === 0) return;

		const targets = new WeakMap<Element, string>();
		const restore = new Map<Text, () => void>();
		let displayed: ResolvedHashes = {};

		function apply(resolved: ResolvedHashes) {
			for (const { text, matches } of texts) {
				if (!node.contains(text)) continue;
				if (matches.every(({ hash }) => displayed[hash] === resolved[hash]))
					continue;

				restore.get(text)?.();
				restore.delete(text);
				const original = text.data;
				const fragment = document.createDocumentFragment();
				let offset = 0;
				for (const { label, index, hash } of matches) {
					const oid = resolved[hash];
					if (!oid) continue;
					const anchor = document.createElement("a");
					anchor.href = `#commit-${oid}`;
					anchor.dir = "ltr";
					anchor.className = "review-commit-link";
					anchor.title = `Go to commit ${oid} (right-click to copy SHA)`;
					anchor.textContent = label;
					targets.set(anchor, oid);
					fragment.append(original.slice(offset, index), anchor);
					offset = index + label.length;
				}
				if (offset === 0) continue;
				const inserted = [...fragment.childNodes];
				text.data = original.slice(offset);
				text.before(fragment);
				restore.set(text, () => {
					for (const part of inserted) part.remove();
					text.data = original;
				});
			}
			displayed = resolved;
		}

		// A repo refresh revalidates the targets without remounting focused links.
		$effect(() => {
			let active = true;
			let applyAfterSelection: (() => void) | undefined;
			void links.resolve([...hashes]).then(
				(resolved) => {
					if (!active) return;
					const whenSelectionEnds = () => {
						const selection = document.getSelection();
						if (
							selection &&
							!selection.isCollapsed &&
							selection.containsNode(node, true)
						)
							return;

						document.removeEventListener("selectionchange", whenSelectionEnds);
						apply(resolved);
					};
					applyAfterSelection = whenSelectionEnds;
					document.addEventListener("selectionchange", whenSelectionEnds);
					whenSelectionEnds();
				},
				(error: unknown) =>
					console.error("Finding the commits a comment names failed", error),
			);
			return () => {
				active = false;
				if (applyAfterSelection)
					document.removeEventListener("selectionchange", applyAfterSelection);
			};
		});

		const handle = (event: MouseEvent) => {
			const anchor =
				event.target instanceof Element && event.target.closest("a");
			const oid = anchor ? targets.get(anchor) : undefined;
			if (!oid) return;
			event.preventDefault();
			if (event.type === "click") links.navigate(oid);
			if (event.type === "contextmenu") {
				event.stopPropagation();
				void showCopyShaMenu(event, oid);
			}
		};

		const events = ["click", "auxclick", "contextmenu"] as const;
		for (const type of events) node.addEventListener(type, handle);
		return () => {
			for (const type of events) node.removeEventListener(type, handle);
			for (const undo of restore.values()) undo();
		};
	};
}
