/* global basename extname */
/*
 * Read local audio file tags (ID3, FLAC, etc.)
 * In Electron: uses music-metadata + chardet
 * In Tauri: uses Rust backend command
 */

const { basename, extname, parse, format } = require("path");

async function readAudioTagsViaElectron(filePath) {
  const { existsSync } = require("fs");
  const { readFile } = require("fs/promises");
  const { parseFile } = require("music-metadata");
  const { detect } = require("chardet");

  const fileName = basename(filePath, extname(filePath));
  try {
    const metaData = await parseFile(filePath);
    metaData.common.title ||= fileName;
    const lyric_url = format({
      ...parse(filePath),
      ext: ".lrc",
      base: undefined,
    });
    //if metadata doesn't include lyric, then try to read from local lyric file
    if (!metaData.common.lyrics && existsSync(lyric_url)) {
      metaData.common.lyrics = [];
      const fileBuffer = await readFile(lyric_url);
      const encoding = detect(fileBuffer);
      const decoder = new TextDecoder(encoding);
      metaData.common.lyrics[0] = decoder.decode(fileBuffer);
    }
    return metaData;
  } catch (error) {
    return {
      error,
      common: {
        title: fileName,
        album: "",
        artist: "",
      },
    };
  }
}

async function readAudioTagsViaTauri(filePath) {
  const fileName = filePath.split("/").pop().replace(/\.[^/.]+$/, "");
  try {
    const tags = await window.TauriBridge.invoke("read_audio_tags", {
      filePath,
    });
    return {
      common: {
        title: tags.title || fileName,
        album: tags.album || "",
        artist: tags.artist || [],
        picture: tags.picture
          ? { data: tags.picture, mime: tags.picture_mime }
          : undefined,
        lyrics: tags.lyrics ? [tags.lyrics] : undefined,
      },
      error: tags.error,
    };
  } catch (e) {
    return {
      error: e,
      common: {
        title: fileName,
        album: "",
        artist: "",
      },
    };
  }
}

module.exports = {
  async readAudioTags(filePath) {
    if (
      typeof window !== "undefined" &&
      window.TauriBridge &&
      window.TauriBridge.isTauri()
    ) {
      return readAudioTagsViaTauri(filePath);
    }
    return readAudioTagsViaElectron(filePath);
  },
};
