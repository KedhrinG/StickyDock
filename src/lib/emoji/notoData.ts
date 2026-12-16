export type EmojiCategory =
  | "Smileys"
  | "Gestures"
  | "People"
  | "Nature"
  | "Food"
  | "Activities"
  | "Objects"
  | "Symbols";

export interface NotoEmojiEntry {
  char: string;
  shortcode: string;
  name: string;
  keywords: string;
  category: EmojiCategory;
}

export const EMOJI_CATEGORIES: EmojiCategory[] = [
  "Smileys",
  "Gestures",
  "People",
  "Nature",
  "Food",
  "Activities",
  "Objects",
  "Symbols",
];

type RawTuple = [string, string, string, string, EmojiCategory];

const RAW_EMOJIS: RawTuple[] = [
  // Smileys
  ["😀", "grinning", "Grinning Face", "happy smile joy", "Smileys"],
  ["😃", "smiley", "Grinning Face Big Eyes", "happy smile", "Smileys"],
  ["😄", "smile", "Grinning Face Smiling Eyes", "happy laugh", "Smileys"],
  ["😁", "grin", "Beaming Face", "happy teeth", "Smileys"],
  ["😆", "laughing", "Grinning Squinting Face", "haha lol", "Smileys"],
  ["😅", "sweat_smile", "Grinning Sweat", "relief whew", "Smileys"],
  ["🤣", "rofl", "Rolling Laughing", "lol lmao", "Smileys"],
  ["😂", "joy", "Tears of Joy", "laugh cry lol", "Smileys"],
  ["🙂", "slightly_smiling_face", "Slightly Smiling", "ok smile", "Smileys"],
  ["😉", "wink", "Winking Face", "flirt playful", "Smileys"],
  ["😊", "blush", "Smiling Eyes Blush", "warm happy", "Smileys"],
  ["😇", "innocent", "Halo Smiling", "angel good", "Smileys"],
  ["🥰", "smiling_face_with_three_hearts", "Smiling Hearts", "love adore", "Smileys"],
  ["😍", "heart_eyes", "Heart Eyes", "love crush", "Smileys"],
  ["🤩", "star_struck", "Star Struck", "wow amazed", "Smileys"],
  ["😘", "kissing_heart", "Blowing Kiss", "love kiss", "Smileys"],
  ["😋", "yum", "Yum", "delicious tasty", "Smileys"],
  ["😛", "stuck_out_tongue", "Tongue Out", "playful silly", "Smileys"],
  ["😜", "stuck_out_tongue_winking_eye", "Wink Tongue", "crazy silly", "Smileys"],
  ["🤪", "zany_face", "Zany Face", "goofy wild", "Smileys"],
  ["🤨", "raised_eyebrow", "Raised Eyebrow", "skeptical hmm", "Smileys"],
  ["🧐", "monocle_face", "Monocle Face", "inspect fancy", "Smileys"],
  ["🤓", "nerd_face", "Nerd Face", "geek smart glasses", "Smileys"],
  ["😎", "sunglasses", "Cool Sunglasses", "cool chill", "Smileys"],
  ["🥳", "partying_face", "Partying Face", "celebrate birthday", "Smileys"],
  ["😏", "smirk", "Smirking Face", "smug sly", "Smileys"],
  ["😒", "unamused", "Unamused Face", "meh bored", "Smileys"],
  ["🙄", "roll_eyes", "Rolling Eyes", "annoyed whatever", "Smileys"],
  ["😬", "grimacing", "Grimacing Face", "awkward yikes", "Smileys"],
  ["😌", "relieved", "Relieved Face", "calm peace", "Smileys"],
  ["😔", "pensive", "Pensive Face", "sad down", "Smileys"],
  ["😪", "sleepy", "Sleepy Face", "tired", "Smileys"],
  ["😴", "sleeping", "Sleeping Face", "zzz nap", "Smileys"],
  ["😷", "mask", "Medical Mask", "sick health", "Smileys"],
  ["🤒", "thermometer_face", "Fever Face", "sick ill", "Smileys"],
  ["🤯", "exploding_head", "Mind Blown", "shocked wow", "Smileys"],
  ["😕", "confused", "Confused Face", "unsure", "Smileys"],
  ["😟", "worried", "Worried Face", "concerned", "Smileys"],
  ["😮", "open_mouth", "Open Mouth", "surprised oh", "Smileys"],
  ["😲", "astonished", "Astonished Face", "shocked", "Smileys"],
  ["😳", "flushed", "Flushed Face", "embarrassed", "Smileys"],
  ["🥺", "pleading_face", "Pleading Face", "puppy please", "Smileys"],
  ["😢", "cry", "Crying Face", "sad tear", "Smileys"],
  ["😭", "sob", "Loudly Crying", "sad tears", "Smileys"],
  ["😤", "triumph", "Steam From Nose", "frustrated proud", "Smileys"],
  ["😠", "angry", "Angry Face", "mad", "Smileys"],
  ["😡", "rage", "Pouting Face", "furious mad", "Smileys"],
  ["🤬", "cursing_face", "Symbols on Mouth", "swear angry", "Smileys"],
  ["💀", "skull", "Skull", "dead spooky", "Smileys"],
  ["👻", "ghost", "Ghost", "boo halloween", "Smileys"],
  ["🤖", "robot", "Robot", "bot ai tech", "Smileys"],
  ["👽", "alien", "Alien", "ufo space", "Smileys"],

  // Gestures
  ["👋", "wave", "Waving Hand", "hello hi bye", "Gestures"],
  ["🤚", "raised_back_of_hand", "Raised Back Hand", "stop", "Gestures"],
  ["✋", "hand", "Raised Hand", "stop highfive", "Gestures"],
  ["👌", "ok_hand", "OK Hand", "perfect nice", "Gestures"],
  ["🤌", "pinched_fingers", "Pinched Fingers", "italian chef", "Gestures"],
  ["✌️", "v", "Victory Hand", "peace two", "Gestures"],
  ["🤞", "crossed_fingers", "Crossed Fingers", "luck hope", "Gestures"],
  ["🤟", "love_you_gesture", "Love You Gesture", "rock", "Gestures"],
  ["🤘", "metal", "Sign of Horns", "rock", "Gestures"],
  ["🤙", "call_me_hand", "Call Me Hand", "shaka phone", "Gestures"],
  ["👈", "point_left", "Point Left", "left", "Gestures"],
  ["👉", "point_right", "Point Right", "right", "Gestures"],
  ["👆", "point_up_2", "Point Up", "up", "Gestures"],
  ["👇", "point_down", "Point Down", "down", "Gestures"],
  ["👍", "+1", "Thumbs Up", "thumbsup yes approve like", "Gestures"],
  ["👎", "-1", "Thumbs Down", "thumbsdown no dislike", "Gestures"],
  ["✊", "fist", "Raised Fist", "power", "Gestures"],
  ["👊", "punch", "Fist Bump", "bro punch", "Gestures"],
  ["👏", "clap", "Clapping Hands", "bravo applause", "Gestures"],
  ["🙌", "raised_hands", "Raising Hands", "hooray celebrate", "Gestures"],
  ["🫶", "heart_hands", "Heart Hands", "love thanks", "Gestures"],
  ["🤝", "handshake", "Handshake", "deal agree", "Gestures"],
  ["🙏", "pray", "Folded Hands", "thanks please hope", "Gestures"],
  ["💪", "muscle", "Flexed Biceps", "strong gym", "Gestures"],
  ["👀", "eyes", "Eyes", "look watch see", "Gestures"],
  ["🧠", "brain", "Brain", "think smart idea", "Gestures"],

  // People
  ["👤", "bust_in_silhouette", "Person Silhouette", "user profile", "People"],
  ["👥", "busts_in_silhouette", "People Silhouettes", "team group", "People"],
  ["🧑‍💻", "technologist", "Technologist", "dev coder developer", "People"],
  ["👩‍🚀", "astronaut", "Astronaut", "space", "People"],
  ["🧙", "mage", "Mage", "wizard magic", "People"],
  ["🕵️", "detective", "Detective", "search investigate", "People"],
  ["🤷", "shrug", "Shrug", "idk dunno", "People"],
  ["🤦", "facepalm", "Facepalm", "oops smh", "People"],
  ["🙋", "raising_hand", "Raising Hand", "question me", "People"],
  ["🏃", "runner", "Running", "fast sprint", "People"],
  ["💃", "dancer", "Dancer", "party fun", "People"],

  // Nature
  ["🐶", "dog", "Dog Face", "puppy pet", "Nature"],
  ["🐱", "cat", "Cat Face", "kitty pet", "Nature"],
  ["🦊", "fox_face", "Fox", "clever", "Nature"],
  ["🐻", "bear", "Bear", "animal", "Nature"],
  ["🐼", "panda_face", "Panda", "cute", "Nature"],
  ["🦁", "lion", "Lion", "king", "Nature"],
  ["🐸", "frog", "Frog", "pepe", "Nature"],
  ["🐧", "penguin", "Penguin", "linux bird", "Nature"],
  ["🦋", "butterfly", "Butterfly", "nature", "Nature"],
  ["🐝", "bee", "Honeybee", "bug honey", "Nature"],
  ["🐢", "turtle", "Turtle", "slow", "Nature"],
  ["🐙", "octopus", "Octopus", "ocean", "Nature"],
  ["🦄", "unicorn", "Unicorn", "magic", "Nature"],
  ["🌸", "cherry_blossom", "Cherry Blossom", "flower pink", "Nature"],
  ["🌹", "rose", "Rose", "flower love", "Nature"],
  ["🌻", "sunflower", "Sunflower", "flower sun", "Nature"],
  ["🌲", "evergreen_tree", "Evergreen Tree", "forest pine", "Nature"],
  ["🍀", "four_leaf_clover", "Four Leaf Clover", "luck irish", "Nature"],
  ["🌵", "cactus", "Cactus", "desert plant", "Nature"],
  ["☀️", "sunny", "Sun", "weather bright day", "Nature"],
  ["🌙", "crescent_moon", "Crescent Moon", "night sleep", "Nature"],
  ["⭐", "star", "Star", "favorite rating", "Nature"],
  ["🌟", "star2", "Glowing Star", "shine sparkle", "Nature"],
  ["⚡", "zap", "High Voltage", "lightning fast energy", "Nature"],
  ["🔥", "fire", "Fire", "hot lit flame", "Nature"],
  ["💧", "droplet", "Droplet", "water", "Nature"],
  ["❄️", "snowflake", "Snowflake", "cold winter", "Nature"],
  ["🌈", "rainbow", "Rainbow", "color pride", "Nature"],
  ["🌊", "ocean", "Water Wave", "sea surf", "Nature"],

  // Food
  ["🍎", "apple", "Red Apple", "fruit", "Food"],
  ["🍋", "lemon", "Lemon", "citrus yellow", "Food"],
  ["🍓", "strawberry", "Strawberry", "berry", "Food"],
  ["🥑", "avocado", "Avocado", "healthy", "Food"],
  ["🍕", "pizza", "Pizza", "food slice", "Food"],
  ["🍔", "hamburger", "Hamburger", "burger food", "Food"],
  ["🌮", "taco", "Taco", "mexican", "Food"],
  ["🍣", "sushi", "Sushi", "japanese", "Food"],
  ["🍜", "ramen", "Steaming Bowl", "noodles soup", "Food"],
  ["🍩", "doughnut", "Doughnut", "sweet donut", "Food"],
  ["🍪", "cookie", "Cookie", "sweet snack", "Food"],
  ["🎂", "birthday", "Birthday Cake", "party cake", "Food"],
  ["☕", "coffee", "Hot Beverage", "cafe espresso tea", "Food"],
  ["🍵", "tea", "Teacup", "matcha green", "Food"],
  ["🍺", "beer", "Beer Mug", "cheers drink", "Food"],
  ["🍷", "wine_glass", "Wine Glass", "drink", "Food"],

  // Activities
  ["🎉", "tada", "Party Popper", "celebrate congrats", "Activities"],
  ["🎊", "confetti_ball", "Confetti Ball", "party", "Activities"],
  ["🎁", "gift", "Wrapped Gift", "present birthday", "Activities"],
  ["🏆", "trophy", "Trophy", "win award first", "Activities"],
  ["🥇", "first_place_medal", "Gold Medal", "winner", "Activities"],
  ["🎯", "dart", "Bullseye", "target goal focus", "Activities"],
  ["🎮", "video_game", "Video Game", "gaming controller", "Activities"],
  ["🎲", "game_die", "Game Die", "dice random", "Activities"],
  ["🎨", "art", "Artist Palette", "design color paint", "Activities"],
  ["🎵", "musical_note", "Musical Note", "music song", "Activities"],
  ["🎧", "headphones", "Headphones", "audio music", "Activities"],
  ["🎬", "clapper", "Clapper Board", "video movie film", "Activities"],
  ["⚽", "soccer", "Soccer Ball", "sport", "Activities"],
  ["🏀", "basketball", "Basketball", "sport", "Activities"],

  // Objects
  ["📝", "memo", "Memo", "note write edit", "Objects"],
  ["📌", "pushpin", "Pushpin", "pin sticky", "Objects"],
  ["📍", "round_pushpin", "Round Pushpin", "pin location", "Objects"],
  ["📎", "paperclip", "Paperclip", "attach", "Objects"],
  ["📅", "date", "Calendar", "schedule event", "Objects"],
  ["📁", "file_folder", "File Folder", "directory", "Objects"],
  ["📂", "open_file_folder", "Open Folder", "files", "Objects"],
  ["📄", "page_facing_up", "Document", "page file", "Objects"],
  ["📚", "books", "Books", "study read docs", "Objects"],
  ["🔖", "bookmark", "Bookmark", "save tag", "Objects"],
  ["💡", "bulb", "Light Bulb", "idea tip", "Objects"],
  ["🔍", "mag", "Magnifying Glass", "search find", "Objects"],
  ["🔑", "key", "Key", "password secret", "Objects"],
  ["🔐", "closed_lock_with_key", "Lock With Key", "secure vault", "Objects"],
  ["🔒", "lock", "Locked", "security private", "Objects"],
  ["🔓", "unlock", "Unlocked", "open", "Objects"],
  ["🛡️", "shield", "Shield", "security protect", "Objects"],
  ["💻", "computer", "Laptop", "pc code work", "Objects"],
  ["🖥️", "desktop_computer", "Desktop Computer", "pc monitor", "Objects"],
  ["📱", "iphone", "Mobile Phone", "smartphone", "Objects"],
  ["⌨️", "keyboard", "Keyboard", "typing shortcut", "Objects"],
  ["📷", "camera", "Camera", "photo image", "Objects"],
  ["🎥", "movie_camera", "Movie Camera", "video record", "Objects"],
  ["🔔", "bell", "Bell", "notification alert", "Objects"],
  ["📣", "mega", "Megaphone", "announce", "Objects"],
  ["⏰", "alarm_clock", "Alarm Clock", "timer reminder", "Objects"],
  ["⏳", "hourglass_flowing_sand", "Hourglass", "wait time", "Objects"],
  ["🚀", "rocket", "Rocket", "launch ship fast", "Objects"],
  ["✈️", "airplane", "Airplane", "travel flight", "Objects"],
  ["🏠", "house", "House", "home", "Objects"],
  ["⚙️", "gear", "Gear", "settings config", "Objects"],
  ["🔧", "wrench", "Wrench", "fix tool", "Objects"],
  ["🔨", "hammer", "Hammer", "build", "Objects"],
  ["🧪", "test_tube", "Test Tube", "test lab", "Objects"],
  ["🐛", "bug", "Bug", "issue debug", "Objects"],
  ["🗑️", "wastebasket", "Wastebasket", "trash delete", "Objects"],
  ["💰", "moneybag", "Money Bag", "budget finance", "Objects"],
  ["💳", "credit_card", "Credit Card", "pay", "Objects"],

  // Symbols
  ["❤️", "heart", "Red Heart", "love like", "Symbols"],
  ["🧡", "orange_heart", "Orange Heart", "love", "Symbols"],
  ["💛", "yellow_heart", "Yellow Heart", "love", "Symbols"],
  ["💚", "green_heart", "Green Heart", "love", "Symbols"],
  ["💙", "blue_heart", "Blue Heart", "love", "Symbols"],
  ["💜", "purple_heart", "Purple Heart", "love", "Symbols"],
  ["🖤", "black_heart", "Black Heart", "love", "Symbols"],
  ["🤍", "white_heart", "White Heart", "love", "Symbols"],
  ["💔", "broken_heart", "Broken Heart", "sad", "Symbols"],
  ["✨", "sparkles", "Sparkles", "magic clean new", "Symbols"],
  ["💥", "boom", "Collision", "bang crash", "Symbols"],
  ["💯", "100", "Hundred Points", "perfect score", "Symbols"],
  ["✅", "white_check_mark", "Check Mark Button", "done yes ok pass", "Symbols"],
  ["☑️", "ballot_box_with_check", "Check Box", "done todo", "Symbols"],
  ["❌", "x", "Cross Mark", "no cancel wrong error", "Symbols"],
  ["⚠️", "warning", "Warning", "alert caution", "Symbols"],
  ["🚫", "no_entry_sign", "Prohibited", "stop block", "Symbols"],
  ["❓", "question", "Question Mark", "help ask", "Symbols"],
  ["❗", "exclamation", "Exclamation Mark", "important alert", "Symbols"],
  ["ℹ️", "information_source", "Information", "info", "Symbols"],
  ["➡️", "arrow_right", "Right Arrow", "next", "Symbols"],
  ["⬅️", "arrow_left", "Left Arrow", "back", "Symbols"],
  ["⬆️", "arrow_up", "Up Arrow", "top", "Symbols"],
  ["⬇️", "arrow_down", "Down Arrow", "bottom", "Symbols"],
  ["🔄", "arrows_counterclockwise", "Sync Arrows", "refresh sync", "Symbols"],
  ["➕", "heavy_plus_sign", "Plus", "add new", "Symbols"],
  ["🏷️", "label", "Label", "tag", "Symbols"],
];

export const NOTO_EMOJIS: NotoEmojiEntry[] = RAW_EMOJIS.map(
  ([char, shortcode, name, keywords, category]) => ({
    char,
    shortcode,
    name,
    keywords,
    category,
  }),
);

const RECENT_KEY = "stickydock_recent_emojis_v1";

export function loadRecentEmojis(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (!raw) return ["👍", "🔥", "✅", "📌", "💡", "🚀", "❤️", "✨"];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.slice(0, 16) : [];
  } catch {
    return ["👍", "🔥", "✅", "📌", "💡", "🚀", "❤️", "✨"];
  }
}

export function recordRecentEmoji(char: string) {
  try {
    const prev = loadRecentEmojis().filter((c) => c !== char);
    localStorage.setItem(RECENT_KEY, JSON.stringify([char, ...prev].slice(0, 16)));
  } catch {
    // Ignore storage errors
  }
}

export function searchEmojis(query: string, limit = 40): NotoEmojiEntry[] {
  const q = query.trim().toLowerCase().replace(/^:/, "");
  if (!q) return NOTO_EMOJIS.slice(0, limit);

  const prefixMatches: NotoEmojiEntry[] = [];
  const otherMatches: NotoEmojiEntry[] = [];

  for (const item of NOTO_EMOJIS) {
    const sc = item.shortcode.toLowerCase();
    const nm = item.name.toLowerCase();
    const kw = item.keywords.toLowerCase();
    if (sc.startsWith(q)) {
      prefixMatches.push(item);
    } else if (sc.includes(q) || nm.includes(q) || kw.includes(q)) {
      otherMatches.push(item);
    }
  }

  return [...prefixMatches, ...otherMatches].slice(0, limit);
}
