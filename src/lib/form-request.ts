export interface FormField {
	readonly key: string;
	readonly label: string;
	readonly placeholder?: string;
	readonly multiline?: boolean;
	readonly required?: boolean;
	readonly defaultValue?: string;
}

export interface FormRequest {
	readonly title: string;
	readonly confirmLabel: string;
	readonly fields: readonly FormField[];
	readonly onsubmit: (values: FormValues) => Promise<void>;
}

/** What was typed into each field of a form, under the field's key. */
export type FormValues = Readonly<Record<string, string>>;

/** What was typed into a field the form is known to have. */
export function typedInto(values: FormValues, key: string): string {
	const value = values[key];
	if (value === undefined) throw new Error(`the form has no field ${key}`);

	return value;
}
