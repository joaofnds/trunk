export const targetIds = (asked: MouseEvent[]) =>
	asked.map(({ target }) => (target as Element).id);
