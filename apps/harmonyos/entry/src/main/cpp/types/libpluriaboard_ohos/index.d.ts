export type PluriaboardSessionHandle = Object;

export const createSession: () => PluriaboardSessionHandle;
export const dispatchJson: (session: PluriaboardSessionHandle, eventJson: string) => string | null;
export const dispatchBatchJson: (session: PluriaboardSessionHandle, eventsJson: string) => string | null;
export const activeLayoutJson: (session: PluriaboardSessionHandle) => string | null;
export const uiStateJson: (session: PluriaboardSessionHandle) => string | null;
export const availableImesJson: (session: PluriaboardSessionHandle) => string | null;
export const unicodeCategoriesJson: (session: PluriaboardSessionHandle) => string | null;
export const unicodeCategoryEntriesJson: (
  session: PluriaboardSessionHandle,
  categoryJson: string
) => string | null;
export const unicodeSearchJson: (
  session: PluriaboardSessionHandle,
  query: string,
  limit: number
) => string | null;
export const unicodeFavoritesJson: (session: PluriaboardSessionHandle) => string | null;
export const unicodeRecentsJson: (session: PluriaboardSessionHandle) => string | null;
export const unicodeToggleFavorite: (session: PluriaboardSessionHandle, symbol: string) => boolean;
