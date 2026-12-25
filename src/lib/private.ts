/** People share pictures of their screen, so the name of their user folder is never shown. */
export const hideUser = (text: string) => text.replace(/([a-z]:([\\/]+)Users\2)[^\\/"]+/gi, "$1…");

export const isUserFolder = (path: string) => /^[a-z]:[\\/]Users[\\/][^\\/]+[\\/]?$/i.test(path);
