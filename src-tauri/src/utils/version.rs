/// 安装器使用的版本号解析，与前端 `Version` 类（major/minor/build/revision）保持一致。
///
/// 原始版本字符串形如 `2.5.11-r268.344e4c6+2509162150`：
/// `-` 之后是 git 信息、`+` 之后是构建元数据，比较时忽略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub build: u64,
    pub revision: u64,
}

impl Version {
    pub fn parse(input: &str) -> Option<Self> {
        let core = input
            .split('+')
            .next()
            .unwrap_or(input)
            .split('-')
            .next()
            .unwrap_or(input)
            .trim();
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
        let build = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
        let revision = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);
        Some(Self {
            major,
            minor,
            build,
            revision,
        })
    }

    #[allow(dead_code)]
    pub fn to_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.build)
    }
}

/// 返回 `a` 与 `b` 的比较结果（负数表示 a < b）。
pub fn compare(a: &str, b: &str) -> i32 {
    match (Version::parse(a), Version::parse(b)) {
        (Some(x), Some(y)) => match x.cmp(&y) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        },
        // 无法解析时视为相等，避免误判
        _ => 0,
    }
}

pub fn is_newer(a: &str, b: &str) -> bool {
    compare(a, b) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prerelease_and_metadata() {
        let v = Version::parse("2.5.11-r268.344e4c6+2509162150").unwrap();
        assert_eq!((v.major, v.minor, v.build), (2, 5, 11));
        assert_eq!(v.to_string(), "2.5.11");
    }

    #[test]
    fn compares() {
        assert_eq!(compare("2.5.11", "2.5.9"), 1);
        assert_eq!(compare("2.5.11.0", "2.5.11"), 0);
        assert!(is_newer("2.6.0", "2.5.11"));
    }
}

