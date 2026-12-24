export const rename = (tabId: string, name: string) => `${tabId} ${name}`;
export function move(
	strip: readonly string[],
	tabId: string,
	groupId?: string,
): string {
	return [...strip, tabId, groupId].join();
}
export type Opened = (path: string, error: string | null) => void;
export class Tab {
	constructor(
		private readonly id: string,
		readonly path: string,
	) {}
	readonly show: (id: string, path: string, times: number) => string = () =>
		this.id;
}
