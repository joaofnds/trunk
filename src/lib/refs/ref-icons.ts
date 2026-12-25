import Archive from "@lucide/svelte/icons/archive";
import Globe from "@lucide/svelte/icons/globe";
import Laptop from "@lucide/svelte/icons/laptop";
import Tag from "@lucide/svelte/icons/tag";
import type { RefType } from "../command-replies.js";

export const REF_ICONS: Record<RefType, typeof Laptop> = {
	LocalBranch: Laptop,
	RemoteBranch: Globe,
	Tag,
	Stash: Archive,
};
