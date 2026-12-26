import type { ShownRepository } from "../../../lib/picker/recent-picker-items.js";

export function shownRepository(name: string, path: string): ShownRepository {
	return { repo: { name, path: path.replace("~", "/Users/me") }, name, path };
}
