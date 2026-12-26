export function rowCell(container: HTMLElement, column: string): HTMLElement {
	const cell = container.querySelector<HTMLElement>(
		`[data-testid=commit-row] [data-column=${column}]`,
	);
	if (!cell) throw new Error(`no row cell for "${column}"`);

	return cell;
}
