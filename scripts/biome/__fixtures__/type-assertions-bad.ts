export function claims(values: Record<string, unknown>): readonly unknown[] {
	return [
		values.name as string,
		values.row as { readonly id: string },
		(values.node as Element).tagName,
		<HTMLElement>values.panel,
	];
}
