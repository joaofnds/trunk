// Written by `just command-types` from the Rust types the backend's events carry. Change
// the Rust type and run it again.

import type { FileLabelStyle, GraphRevision, UpdateStatus } from "./command-replies.js";

export type MachineLink = { readonly machine: string, 
/**
 * False while the window has repositories open there that no connection reaches.
 */
readonly connected: boolean, 
/**
 * `None` when the machine is not connected with no try made.
 */
readonly reason: string | null, readonly needs_a_change: boolean, };

export type RepoChanged = { readonly repo: RepoPath, readonly change: WhatChanged, };

export type RepoPath = string;

export type WatchUnavailable = { readonly repo: RepoPath, };

export type WhatChanged = { readonly "kind": "unscoped" } | { readonly "kind": "files", readonly paths: ReadonlyArray<string>, } | { readonly "kind": "refs", readonly revision: GraphRevision, readonly worktree_context_changed: boolean, } | { readonly "kind": "command", readonly revision: GraphRevision | null, } | { readonly "kind": "server_replaced" };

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
