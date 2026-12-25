// Written by `just command-types` from the Rust types the backend's events carry. Change
// the Rust type and run it again.

import type { FileLabelStyle, UpdateStatus } from "./command-replies.js";

export type MachineLink = { readonly machine: string, 
/**
 * False while the window has repositories open there that no connection reaches.
 */
readonly connected: boolean, 
/**
 * Why the last try at connecting failed, in the words the user is shown.
 * `None` when the machine is not connected with no try made.
 */
readonly reason: string | null, 
/**
 * The last try failed for something a later try alone does not mend, such as
 * Tailscale off on this machine or Trunk not serving on that one.
 */
readonly needs_a_change: boolean, };

export type RepoChanged = { readonly repo: RepoPath, 
/**
 * The files the change touched, relative to the repository's root and sorted. Empty
 * where the writer could not say, so every subscriber refreshes.
 */
readonly paths: ReadonlyArray<string>, readonly graph_revision: number | null, readonly refs_only: boolean, readonly command_completed: boolean, 
/**
 * The server that answered for the repository ended and this one took its place. It
 * numbers its graphs from its own start, so the window forgets the number of the
 * graph it shows and reads again what it shows.
 */
readonly server_replaced: boolean, };

export type RepoPath = string;

export type WatchUnavailable = { readonly repo: RepoPath, };

export interface EventPayloads {
	readonly "file-history-find": null;
	readonly "file-label-style-changed": FileLabelStyle;
	readonly "file-label-style-save-failed": null;
	readonly "machine-connection-changed": MachineLink;
	readonly "repo-changed": RepoChanged;
	readonly "review-toggle": null;
	readonly "reviews-changed": string | null;
	readonly "search-toggle": null;
	readonly "settings-open": null;
	readonly "updates-changed": UpdateStatus;
	readonly "updates-open": null;
	readonly "watch-unavailable": WatchUnavailable;
}
