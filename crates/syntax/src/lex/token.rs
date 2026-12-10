use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token<'source> {
    pub kind: TokenKind,
    pub text: &'source str,
    pub byte_offset: u32,
    pub(crate) byte_length: u32,
}

impl Token<'_> {
    pub fn end_offset(self) -> u32 {
        self.byte_offset + self.byte_length
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenKind {
    Integer,
    Imaginary,
    String,
    RawString,
    FormatStringStart,
    FormatStringText,
    FormatStringInterpolationStart,
    FormatStringInterpolationEnd,
    FormatStringEnd,
    Char,
    Boolean,
    Float,
    Identifier,
    Comment,
    DocComment,
    FileComment,
    Shebang,
    Semicolon,
    LeftParen,
    RightParen,
    LeftSquareBracket,
    RightSquareBracket,
    LeftCurlyBrace,
    RightCurlyBrace,
    LeftAngleBracket,
    RightAngleBracket,
    Arrow,
    ArrowDouble,
    Equal,
    EqualDouble,
    NotEqual,
    GreaterThanOrEqual,
    LessThanOrEqual,
    Colon,
    Pipe,
    PipeDouble,
    Pipeline,
    Ampersand,
    AmpersandDouble,
    Plus,
    Minus,
    Star,
    Slash,
    PlusEqual,
    MinusEqual,
    StarEqual,
    SlashEqual,
    PercentEqual,
    AmpersandEqual,
    PipeEqual,
    CaretEqual,
    ShiftLeftEqual,
    ShiftRightEqual,
    AndNotEqual,
    Caret,
    Percent,
    Bang,
    QuestionMark,
    Dot,
    Comma,
    Hash,
    DotDot,
    DotDotEqual,
    Ellipsis,
    Backtick,
    ShiftLeft,
    ShiftRight,
    AndNot,
    Function,
    Let,
    If,
    Else,
    Match,
    Enum,
    Struct,
    Type,
    Interface,
    Impl,
    Const,
    Var,
    Return,
    Defer,
    Import,
    Mut,
    Pub,
    For,
    In_,
    While,
    Loop,
    Break,
    Continue,
    Select,
    Task,
    Try,
    Recover,
    Assert,
    As,
    Directive,
    EOF,
    Placeholder,
    Error,
}

const KEYWORDS: [(&str, TokenKind); 29] = [
    ("fn", TokenKind::Function),
    ("let", TokenKind::Let),
    ("if", TokenKind::If),
    ("else", TokenKind::Else),
    ("match", TokenKind::Match),
    ("enum", TokenKind::Enum),
    ("struct", TokenKind::Struct),
    ("type", TokenKind::Type),
    ("interface", TokenKind::Interface),
    ("impl", TokenKind::Impl),
    ("const", TokenKind::Const),
    ("var", TokenKind::Var),
    ("return", TokenKind::Return),
    ("defer", TokenKind::Defer),
    ("import", TokenKind::Import),
    ("mut", TokenKind::Mut),
    ("pub", TokenKind::Pub),
    ("for", TokenKind::For),
    ("in", TokenKind::In_),
    ("while", TokenKind::While),
    ("loop", TokenKind::Loop),
    ("break", TokenKind::Break),
    ("continue", TokenKind::Continue),
    ("select", TokenKind::Select),
    ("task", TokenKind::Task),
    ("try", TokenKind::Try),
    ("recover", TokenKind::Recover),
    ("assert", TokenKind::Assert),
    ("as", TokenKind::As),
];

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use TokenKind::*;
        let text = match self {
            Integer => "integer",
            Imaginary => "imaginary",
            String => "string",
            RawString => "raw string",
            FormatStringStart | FormatStringText | FormatStringEnd => "format string",
            FormatStringInterpolationStart | LeftCurlyBrace => "`{`",
            FormatStringInterpolationEnd | RightCurlyBrace => "`}`",
            Char => "rune",
            Boolean => "boolean",
            Float => "float",
            Identifier => "identifier",
            Comment => "comment",
            DocComment => "doc comment",
            FileComment => "file comment",
            Shebang => "shebang",
            Semicolon => "`;`",
            LeftParen => "`(`",
            RightParen => "`)`",
            LeftSquareBracket => "`[`",
            RightSquareBracket => "`]`",
            LeftAngleBracket => "`<`",
            RightAngleBracket => "`>`",
            Arrow => "`->`",
            ArrowDouble => "`=>`",
            Equal => "`=`",
            EqualDouble => "`==`",
            NotEqual => "`!=`",
            GreaterThanOrEqual => "`>=`",
            LessThanOrEqual => "`<=`",
            Colon => "`:`",
            Pipe => "`|`",
            PipeDouble => "`||`",
            Pipeline => "`|>`",
            Ampersand => "`&`",
            AmpersandDouble => "`&&`",
            Plus => "`+`",
            Minus => "`-`",
            Star => "`*`",
            Slash => "`/`",
            PlusEqual => "`+=`",
            MinusEqual => "`-=`",
            StarEqual => "`*=`",
            SlashEqual => "`/=`",
            PercentEqual => "`%=`",
            AmpersandEqual => "`&=`",
            PipeEqual => "`|=`",
            CaretEqual => "`^=`",
            ShiftLeftEqual => "`<<=`",
            ShiftRightEqual => "`>>=`",
            AndNotEqual => "`&^=`",
            Caret => "`^`",
            Percent => "`%`",
            Bang => "`!`",
            QuestionMark => "`?`",
            Dot => "`.`",
            Comma => "`,`",
            Hash => "`#`",
            DotDot => "`..`",
            DotDotEqual => "`..=`",
            Ellipsis => "`...`",
            Backtick => "`` ` ``",
            ShiftLeft => "`<<`",
            ShiftRight => "`>>`",
            AndNot => "`&^`",
            Directive => "directive",
            EOF => "end of file",
            Placeholder => "placeholder",
            Error => "error",
            _ => {
                return match self.keyword_spelling() {
                    Some(spelling) => write!(f, "`{spelling}`"),
                    None => write!(f, "{self:?}"),
                };
            }
        };

        write!(f, "{text}")
    }
}

impl TokenKind {
    pub fn is_comment(self) -> bool {
        matches!(
            self,
            TokenKind::Comment | TokenKind::DocComment | TokenKind::FileComment
        )
    }

    pub(crate) fn from_keyword(text: &str) -> Option<Self> {
        KEYWORDS
            .iter()
            .find(|(spelling, _)| *spelling == text)
            .map(|(_, kind)| *kind)
    }

    pub fn keyword_spellings() -> impl Iterator<Item = &'static str> {
        KEYWORDS.iter().map(|(spelling, _)| *spelling)
    }

    pub fn is_keyword(self) -> bool {
        self.keyword_spelling().is_some()
    }

    fn keyword_spelling(self) -> Option<&'static str> {
        KEYWORDS
            .iter()
            .find(|(_, kind)| *kind == self)
            .map(|(spelling, _)| *spelling)
    }

    pub(crate) fn from_three_char_symbol(c1: char, c2: char, c3: char) -> Option<Self> {
        match (c1, c2, c3) {
            ('.', '.', '=') => Some(TokenKind::DotDotEqual),
            ('.', '.', '.') => Some(TokenKind::Ellipsis),
            ('<', '<', '=') => Some(TokenKind::ShiftLeftEqual),
            ('>', '>', '=') => Some(TokenKind::ShiftRightEqual),
            ('&', '^', '=') => Some(TokenKind::AndNotEqual),
            _ => None,
        }
    }

    pub(crate) fn from_two_char_symbol(c1: char, c2: char) -> Option<Self> {
        use TokenKind::*;

        match (c1, c2) {
            ('-', '>') => Some(Arrow),
            ('=', '>') => Some(ArrowDouble),
            ('=', '=') => Some(EqualDouble),
            ('!', '=') => Some(NotEqual),
            ('>', '=') => Some(GreaterThanOrEqual),
            ('<', '=') => Some(LessThanOrEqual),
            ('|', '|') => Some(PipeDouble),
            ('|', '>') => Some(Pipeline),
            ('&', '&') => Some(AmpersandDouble),
            ('.', '.') => Some(DotDot),
            ('+', '=') => Some(PlusEqual),
            ('-', '=') => Some(MinusEqual),
            ('*', '=') => Some(StarEqual),
            ('/', '=') => Some(SlashEqual),
            ('%', '=') => Some(PercentEqual),
            ('&', '=') => Some(AmpersandEqual),
            ('|', '=') => Some(PipeEqual),
            ('^', '=') => Some(CaretEqual),
            ('&', '^') => Some(AndNot),
            ('<', '<') => Some(ShiftLeft),
            ('>', '>') => Some(ShiftRight),
            _ => None,
        }
    }

    pub(crate) fn from_one_char_symbol(character: char) -> Option<Self> {
        use TokenKind::*;

        match character {
            '(' => Some(LeftParen),
            ')' => Some(RightParen),
            '[' => Some(LeftSquareBracket),
            ']' => Some(RightSquareBracket),
            '{' => Some(LeftCurlyBrace),
            '}' => Some(RightCurlyBrace),
            '<' => Some(LeftAngleBracket),
            '>' => Some(RightAngleBracket),
            '=' => Some(Equal),
            ':' => Some(Colon),
            '|' => Some(Pipe),
            '&' => Some(Ampersand),
            '+' => Some(Plus),
            '-' => Some(Minus),
            '*' => Some(Star),
            '^' => Some(Caret),
            '%' => Some(Percent),
            '!' => Some(Bang),
            '?' => Some(QuestionMark),
            '.' => Some(Dot),
            ',' => Some(Comma),
            '#' => Some(Hash),
            _ => None,
        }
    }
}
