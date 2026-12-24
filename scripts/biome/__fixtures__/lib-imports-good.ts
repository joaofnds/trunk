import { displayPath } from "../../../src/lib/files/file-status.js";
import type { Searchable } from "../../../src/lib/repo/find-request.svelte.js";
import Badge from "../../../src/lib/ui/Badge.svelte";

export const components = [displayPath, Badge];
export type View = Searchable;
