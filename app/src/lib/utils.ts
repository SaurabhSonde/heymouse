import { createCn } from "cn/engine";

// Merge tables built by `cn build` from src/index.css, so cn knows the
// design's named text sizes, radii and shadows. Without them `text-body`
// would read as a colour and lose to `text-sub`. Regenerated before every
// dev and build run (see package.json); the file is not committed.
import tables from "./cn-tables";

export const cn = createCn(tables);
