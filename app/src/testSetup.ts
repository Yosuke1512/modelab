// テストは日本語の表示で確かめる（Node の navigator.language は en-US なので、既定では英語になる）
import { setLang } from "./i18n";

setLang("ja");
